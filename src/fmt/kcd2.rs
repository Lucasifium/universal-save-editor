//! Kingdom Come: Deliverance II: the save data inside a `.whs` (the `kcd` layer unpacks it).
//!
//! The data is a u32 version, then records `[u16 id][u32 length][payload]`; most payloads are
//! records again. The part read here:
//!
//! - `01F4` (the game) → `01F7` (world state) → `20A7` text values such as `level\0<place>\0`.
//! - `01F4` → `01F8` (RPG state) → `7308` → `3529` → `1161` → `115E` souls. A soul is two
//!   16-byte GUIDs, then records: `12F9` holds the soul's name and the u64 id of the entity that
//!   plays it (the player's soul is `Dude`, with an entity; a second `Dude` without one is a copy
//!   the game keeps), `1301` → `0000` holds the inventory: a 16-byte GUID, a name, then records.
//!   Records `0001` are items: the item's own 16-byte GUID, a u32, the item kind's 16-byte GUID
//!   (Windows byte order), then records; `0000` in them is the u32 count.
//!
//! Groschen are items of kind `5ef63059-322e-4e1b-abe8-926e100c770e` (the id the first game's
//! console commands use for money). The count is changed in place, so nothing moves. Worked out
//! on public saves; skills and stats are stored as experience whose scale isn't known, so they
//! aren't shown.

use super::fields::{Builder, Checksum, Kind};
use crate::tree::TreeDoc;

pub const KIND: &str = "Kingdom Come: Deliverance II save";

/// Groschen, as the GUID's bytes are stored.
const MONEY: [u8; 16] = [0x59, 0x30, 0xf6, 0x5e, 0x2e, 0x32, 0x1b, 0x4e, 0xab, 0xe8, 0x92, 0x6e, 0x10, 0x0c, 0x77, 0x0e];
const MAX_GROSCHEN: i64 = 9_999_999;

fn u16_at(d: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(d.get(at..at.checked_add(2)?)?.try_into().ok()?))
}

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// The records in `d[a..b]` as (id, payload start, payload end); None unless they fill it exactly.
fn records(d: &[u8], a: usize, b: usize) -> Option<Vec<(u16, usize, usize)>> {
    let mut out = Vec::new();
    let mut p = a;
    while p < b {
        let id = u16_at(d, p)?;
        let len = u32_at(d, p + 2)? as usize;
        let end = (p + 6).checked_add(len).filter(|e| *e <= b)?;
        out.push((id, p + 6, end));
        p = end;
    }
    (p == b).then_some(out)
}

/// The records after the version, up to the end record (`01FA`); the file may end with padding.
fn top(d: &[u8]) -> Option<Vec<(u16, usize, usize)>> {
    let mut out = Vec::new();
    let mut p = 4;
    loop {
        let id = u16_at(d, p)?;
        let len = u32_at(d, p + 2)? as usize;
        let end = (p + 6).checked_add(len).filter(|e| *e <= d.len())?;
        out.push((id, p + 6, end));
        if id == 0x01FA {
            return Some(out);
        }
        p = end;
    }
}

/// The one record `id` in `d[a..b]`.
fn only(d: &[u8], a: usize, b: usize, id: u16) -> Option<(usize, usize)> {
    let mut found = records(d, a, b)?.into_iter().filter(|r| r.0 == id);
    let (_, s, e) = found.next()?;
    found.next().is_none().then_some((s, e))
}

pub fn looks(d: &[u8]) -> bool {
    u32_at(d, 0).is_some_and(|v| (1..0x1000).contains(&v))
        && u16_at(d, 4) == Some(0x01F5)
        && u32_at(d, 6).and_then(|n| (n as usize).checked_add(10)).is_some_and(|at| u16_at(d, at) == Some(0x01F4))
}

fn text(d: &[u8], a: usize, b: usize) -> Option<(String, usize)> {
    let end = a + d.get(a..b)?.iter().position(|c| *c == 0)?;
    Some((String::from_utf8_lossy(&d[a..end]).into_owned(), end + 1))
}

/// The place the save was made in (`level` in the world state).
fn place(d: &[u8], game: (usize, usize)) -> Option<String> {
    let (s, e) = only(d, game.0, game.1, 0x01F7)?;
    for (id, a, b) in records(d, s, e)? {
        if id == 0x20A7 {
            let (key, at) = text(d, a, b)?;
            if key == "level" {
                return Some(text(d, at, b)?.0);
            }
        }
    }
    None
}

/// The player's soul: the `Dude` soul that an entity plays.
fn player(d: &[u8], game: (usize, usize)) -> Option<(usize, usize)> {
    let (s, e) = only(d, game.0, game.1, 0x01F8)?;
    let (s, e) = only(d, s, e, 0x7308)?;
    let (s, e) = only(d, s, e, 0x3529)?;
    let (s, e) = only(d, s, e, 0x1161)?;
    let mut found = None;
    for (id, a, b) in records(d, s, e)? {
        if id != 0x115E || b < a + 32 {
            continue;
        }
        let Some(fields) = records(d, a + 32, b) else { continue };
        let plays = fields.iter().any(|&(f, x, y)| f == 0x12F9 && y >= x + 13 && d[x..x + 5] == *b"Dude\0" && d[x + 5..x + 13] != [0; 8]);
        if plays {
            if found.is_some() {
                return None;
            }
            found = Some((a + 32, b));
        }
    }
    found
}

struct Inventory {
    items: usize,
    /// Where each groschen count is.
    groschen: Vec<usize>,
}

fn inventory(d: &[u8], soul: (usize, usize)) -> Option<Inventory> {
    let (s, e) = only(d, soul.0, soul.1, 0x1301)?;
    let (_, a, b) = records(d, s, e)?.into_iter().find(|r| r.0 == 0)?;
    let (_, at) = text(d, a + 16, b)?;
    let mut inv = Inventory { items: 0, groschen: vec![] };
    for (id, x, y) in records(d, at, b)? {
        if id != 1 {
            continue;
        }
        inv.items += 1;
        if y < x + 36 || d[x + 20..x + 36] != MONEY {
            continue;
        }
        let (_, c, end) = records(d, x + 36, y)?.into_iter().find(|r| r.0 == 0)?;
        if end != c + 4 {
            return None;
        }
        inv.groschen.push(c);
    }
    Some(inv)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let fail = || "not a Kingdom Come: Deliverance II save".to_string();
    if !looks(d) {
        return Err(fail());
    }
    let parts = top(d).ok_or_else(fail)?;
    let (_, s, e) = parts.into_iter().find(|r| r.0 == 0x01F4).ok_or_else(fail)?;
    let soul = player(d, (s, e)).ok_or_else(fail)?;
    let inv = inventory(d, soul).ok_or_else(fail)?;
    let mut b = Builder::new(d);
    if let Some(p) = place(d, (s, e)) {
        b.info(&["Save", "Place"], p);
    }
    b.info(&["Henry", "Items carried"], inv.items as u64);
    // The biggest stack is the purse; smaller ones (a reward not yet merged) stay in the Tree.
    let mut stacks = inv.groschen.clone();
    stacks.sort_by_key(|at| std::cmp::Reverse(u32_at(d, *at).unwrap_or(0)));
    for (i, at) in stacks.iter().enumerate() {
        let n = format!("Stack {}", i + 1);
        let path: Vec<&str> = if i == 0 { vec!["Henry", "Groschen"] } else { vec!["Henry", "Other groschen stacks", &n] };
        b.ranged(&path, *at, Kind::U32, 0, MAX_GROSCHEN).ok_or_else(fail)?;
    }
    if stacks.is_empty() {
        b.info(&["Henry", "Groschen"], 0u64);
    }
    Ok(b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(id: u16, body: &[u8]) -> Vec<u8> {
        let mut v = id.to_le_bytes().to_vec();
        v.extend((body.len() as u32).to_le_bytes());
        v.extend_from_slice(body);
        v
    }

    fn item(kind: &[u8; 16], count: u32) -> Vec<u8> {
        let mut v = vec![0x11; 16];
        v.extend(12u32.to_le_bytes());
        v.extend_from_slice(kind);
        v.extend(rec(0, &count.to_le_bytes()));
        v.extend(rec(2, &0x200u32.to_le_bytes()));
        rec(1, &v)
    }

    fn soul(name: &str, entity: u64, items: &[Vec<u8>]) -> Vec<u8> {
        let mut who = format!("{name}\0").into_bytes();
        who.extend(entity.to_le_bytes());
        who.extend([0; 4]);
        let mut inv = vec![0x22; 16];
        inv.extend(format!("{name}\0").as_bytes());
        inv.extend(rec(0, &[0x33; 26]));
        for i in items {
            inv.extend_from_slice(i);
        }
        let mut v = vec![0x44; 32];
        v.extend(rec(0x12F9, &who));
        v.extend(rec(0x12FB, &[0; 12]));
        v.extend(rec(0x1301, &rec(0, &inv)));
        rec(0x115E, &v)
    }

    fn save(souls: &[Vec<u8>]) -> Vec<u8> {
        let mut level = b"level\0kutnohorsko\0".to_vec();
        level = rec(0x20A7, &level);
        let world = rec(0x01F7, &[rec(0x20A8, b"version\0\x23\0\0\0"), level].concat());
        let list = rec(0x1161, &souls.concat());
        let rpg = rec(0x01F8, &rec(0x7308, &[rec(0x3529, &list), rec(0x3530, &[1, 2])].concat()));
        let mut d = 23u32.to_le_bytes().to_vec();
        d.extend(rec(0x01F5, b"header"));
        d.extend(rec(0x01F4, &[rec(0x01F6, &[0; 8]), world, rpg].concat()));
        d.extend(rec(0x01FA, &[]));
        d.push(0);
        d
    }

    #[test]
    fn groschen_of_the_player_are_edited_in_place() {
        let sword = [7u8; 16];
        let d = save(&[soul("Dude", 0, &[item(&MONEY, 5)]), soul("horse", 9, &[]), soul("Dude", 30583, &[item(&sword, 1), item(&MONEY, 499), item(&MONEY, 214_493)])]);
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.view.pointer("/Henry/Groschen").unwrap(), 214_493);
        assert_eq!(t.view.pointer("/Henry/Other groschen stacks/Stack 2").unwrap(), 499);
        assert_eq!(t.view.pointer("/Henry/Items carried").unwrap(), 3);
        assert_eq!(t.view.pointer("/Save/Place").unwrap(), "kutnohorsko");
        assert_eq!(t.to_bytes().unwrap(), d);
        t.set("/Henry/Groschen", serde_json::json!(1_000_000)).unwrap();
        assert!(t.set("/Henry/Groschen", serde_json::json!(-1)).is_err());
        assert!(t.set("/Henry/Groschen", serde_json::json!(MAX_GROSCHEN + 1)).is_err());
        let out = t.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        let again = parse(&out).unwrap();
        assert_eq!(again.view.pointer("/Henry/Groschen").unwrap(), 1_000_000);
        let at = d.windows(4).position(|w| w == 214_493u32.to_le_bytes()).unwrap();
        assert_eq!(out[at..at + 4], 1_000_000u32.to_le_bytes());
        assert_eq!(out[..at], d[..at], "only the count changes");
        assert_eq!(out[at + 4..], d[at + 4..], "only the count changes");
    }

    #[test]
    fn a_player_without_groschen_reads_zero() {
        let d = save(&[soul("Dude", 1, &[])]);
        let t = parse(&d).unwrap();
        assert_eq!(t.view.pointer("/Henry/Groschen").unwrap(), 0);
        assert!(!t.editable.contains_key("/Henry/Groschen"));
    }

    #[test]
    fn other_data_is_refused() {
        assert!(!looks(&[0u8; 64]));
        assert!(parse(&save(&[soul("Dude", 0, &[])])).is_err(), "no soul an entity plays");
        assert!(parse(&save(&[soul("Dude", 1, &[]), soul("Dude", 2, &[])])).is_err(), "two players");
        let mut d = save(&[soul("Dude", 1, &[])]);
        d.truncate(d.len() - 3);
        assert!(parse(&d).is_err(), "no end record");
    }

    #[test]
    fn damaged_data_never_panics() {
        let d = save(&[soul("Dude", 1, &[item(&MONEY, 7)])]);
        for n in 0..d.len() {
            let _ = parse(&d[..n]);
        }
        for i in 0..d.len() {
            for v in [0x00, 0x7F, 0xFF] {
                let mut x = d.clone();
                x[i] = v;
                let _ = parse(&x);
            }
        }
    }

    /// Public saves: `KCD2_SAMPLES=dir cargo test --release --lib kcd2_real -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn kcd2_real() {
        let dir = std::env::var("KCD2_SAMPLES").unwrap();
        let mut n = 0;
        for e in std::fs::read_dir(dir).unwrap() {
            let path = e.unwrap().path();
            let file = std::fs::read(&path).unwrap();
            let (p, inner) = super::super::kcd::open(&file).unwrap();
            let mut t = parse(&inner).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            println!("{}: {}", path.display(), serde_json::to_string(&t.view).unwrap());
            assert_eq!(t.to_bytes().unwrap(), inner);
            if t.editable.contains_key("/Henry/Groschen") {
                t.set("/Henry/Groschen", serde_json::json!(123_456)).unwrap();
                let edited = t.to_bytes().unwrap();
                let out = super::super::kcd::close(&p, &edited).unwrap();
                let (_, back) = super::super::kcd::open(&out).unwrap();
                assert_eq!(parse(&back).unwrap().view.pointer("/Henry/Groschen").unwrap(), 123_456);
            }
            n += 1;
        }
        assert!(n > 0);
    }
}
