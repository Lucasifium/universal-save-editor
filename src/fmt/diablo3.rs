//! Diablo III on consoles, `account.dat`: the Ultimate Evil Edition (PlayStation 4) and the Eternal
//! Collection (Switch). Each byte is mixed with the ones before it, and what comes out is a
//! protobuf message from byte 8 on. Field 20 is there once for each kind of hero (normal, Hardcore,
//! seasonal) and holds what that kind shares: the paragon level in field 8 and the currencies in
//! field 9, each with its amount in field 2 and its number in field 3.
//!
//! The mixing is a port from apollo-lib (GPL-3.0-or-later; see THIRD_PARTY_NOTICES.md).

use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::ops::Range;

pub const KIND: &str = "Diablo III (console) save";

const KEYS: (u32, u32) = (0x305F_92D8, 0x2EC9_A01B);
/// The first bytes are the message's own head, and only two of them change.
const HEAD: ([u8; 3], [u8; 3]) = ([0x13, 0xD4, 0xDB], [0xD0, 0xE6, 0x4D]);
const START: usize = 8;
const MOST: i64 = i32::MAX as i64;
const HEROES: u64 = 20;
const PARAGON: u64 = 8;
const CURRENCIES: u64 = 9;

/// Currencies by number, as the game's own list has them.
const NAMES: [(u64, &str); 17] = [
    (0, "Gold"), (1, "Blood Shards"), (3, "Reusable Parts"), (4, "Arcane Dust"), (5, "Veiled Crystal"), (6, "Death's Breath"),
    (7, "Forgotten Soul"), (8, "Khanduran Rune"), (9, "Caldeum Nightshade"), (10, "Arreat War Tapestry"), (11, "Corrupted Angel Flesh"),
    (12, "Westmarch Holy Water"), (13, "Heart of Fright"), (14, "Vial of Putridness"), (15, "Idol of Terror"), (16, "Leoric's Regret"),
    (20, "Greater Rift Keystone"),
];

/// Mixes the bytes, or takes that off again: the key takes in the plain byte mixed with its own.
fn mix(d: &[u8], open: bool) -> Vec<u8> {
    let (mut a, mut b) = KEYS;
    d.iter()
        .map(|&c| {
            let out = c ^ a as u8;
            let taken = if open { out } else { c } ^ a as u8;
            a = a >> 8 | b << 24;
            b = b >> 8 | u32::from(taken) << 24;
            out
        })
        .collect()
}

fn varint(d: &[u8], at: &mut usize) -> Option<u64> {
    let mut out = 0u64;
    for shift in (0..64).step_by(7) {
        let b = *d.get(*at)?;
        *at += 1;
        out |= u64::from(b & 0x7F) << shift;
        if b < 0x80 {
            return Some(out);
        }
    }
    None
}

fn put_varint(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push(v as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

/// One field of a message: its number and type, and where it starts and its value is.
struct Field {
    number: u64,
    wire: u64,
    from: usize,
    value: Range<usize>,
}

fn fields(d: &[u8]) -> Option<Vec<Field>> {
    let mut out = vec![];
    let mut at = 0;
    while at < d.len() {
        let from = at;
        let tag = varint(d, &mut at)?;
        let start = at;
        let (number, wire) = (tag >> 3, tag & 7);
        let value = match wire {
            0 => {
                varint(d, &mut at)?;
                start..at
            }
            1 => start..start + 8,
            2 => {
                let n = usize::try_from(varint(d, &mut at)?).ok()?;
                at..at.checked_add(n)?
            }
            5 => start..start + 4,
            _ => return None,
        };
        if number == 0 || value.end > d.len() {
            return None;
        }
        at = value.end;
        out.push(Field { number, wire, from, value });
    }
    Some(out)
}

fn number(d: &[u8], f: &[Field], number: u64) -> Option<u64> {
    let f = f.iter().find(|f| f.number == number && f.wire == 0)?;
    varint(d, &mut f.value.start.clone())
}

/// One kind of hero: its number, the paragon level, and each currency with its amount.
struct Purse {
    kind: u64,
    paragon: Option<u64>,
    held: Vec<(u64, u64)>,
}

fn purses(d: &[u8]) -> Option<Vec<Purse>> {
    let mut out = vec![];
    for f in fields(d)?.iter().filter(|f| f.number == HEROES && f.wire == 2) {
        let d = &d[f.value.clone()];
        let parts = fields(d)?;
        let mut held = vec![];
        for f in parts.iter().filter(|f| f.number == CURRENCIES && f.wire == 2) {
            let d = &d[f.value.clone()];
            for f in fields(d)?.iter().filter(|f| f.number == 1 && f.wire == 2) {
                let d = &d[f.value.clone()];
                let parts = fields(d)?;
                held.push((number(d, &parts, 3)?, number(d, &parts, 2)?));
            }
        }
        let kind = number(d, &parts, 1).filter(|k| *k < 4)?;
        out.push(Purse { kind, paragon: number(d, &parts, PARAGON), held });
    }
    Some(out)
}

/// The message with the amounts replaced, in the order `purses` reads them, going down along `path`.
fn rewrite(d: &[u8], path: &[u64], amounts: &mut dyn Iterator<Item = u64>) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(d.len());
    for f in fields(d)? {
        let old = &d[f.value.clone()];
        let new = match path {
            [] if f.number == 2 && f.wire == 0 => {
                let mut new = vec![];
                put_varint(&mut new, amounts.next()?);
                new
            }
            [step, rest @ ..] if f.number == *step && f.wire == 2 => rewrite(old, rest, amounts)?,
            _ => old.to_vec(),
        };
        if new == old {
            out.extend(&d[f.from..f.value.end]);
            continue;
        }
        put_varint(&mut out, f.number << 3 | f.wire);
        if f.wire == 2 {
            put_varint(&mut out, new.len() as u64);
        }
        out.extend(new);
    }
    Some(out)
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > START && d[..3] == HEAD.0 && d[4..7] == HEAD.1
}

/// Puts the amounts, eight bytes each, back into the message.
fn put(outer: &[u8], amounts: &[u8]) -> Vec<u8> {
    let plain = mix(outer, true);
    let mut amounts = amounts.chunks_exact(8).map(|c| u64::from_le_bytes(c.try_into().unwrap_or_default()));
    match rewrite(&plain[START..], &[HEROES, CURRENCIES, 1], &mut amounts) {
        Some(new) => mix(&[&plain[..START], &new].concat(), false),
        None => vec![],
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err(problem!(OtherFile, "not a Diablo III account file").into());
    }
    let purses = purses(&mix(d, true)[START..]).ok_or(problem!(Damaged, "this account file could not be read"))?;
    let amounts: Vec<u8> = purses.iter().flat_map(|p| &p.held).flat_map(|(_, n)| n.to_le_bytes()).collect();
    if amounts.is_empty() {
        return Err(problem!(NoPlayer, "no hero has been made in this account file yet").into());
    }
    let mut b = Builder::new(&amounts);
    let mut at = 0;
    for p in &purses {
        let who = format!("Group {}", p.kind + 1);
        if let (Some(level), false) = (p.paragon, p.held.is_empty()) {
            b.info(&["Paragon level", &who], level);
        }
        for (kind, n) in &p.held {
            if let Some((_, name)) = NAMES.iter().find(|x| x.0 == *kind) {
                b.ranged(&["Currencies", name, &who], at, Kind::U64, 0, MOST.max(i64::try_from(*n).unwrap_or(i64::MAX)));
            }
            at += 8;
        }
    }
    b.inside(d, put);
    Ok(b.finish(KIND, Checksum::None).with_note(tx("Close the emulator first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn message(number: u64, inner: &[u8]) -> Vec<u8> {
        let mut out = vec![];
        put_varint(&mut out, number << 3 | 2);
        put_varint(&mut out, inner.len() as u64);
        out.extend(inner);
        out
    }

    fn amount(number: u64, v: u64) -> Vec<u8> {
        let mut out = vec![];
        put_varint(&mut out, number << 3);
        put_varint(&mut out, v);
        out
    }

    fn sample() -> Vec<u8> {
        let currency = |kind, n| message(1, &[amount(1, 0xFFFF_FFFF), amount(2, n), amount(3, kind)].concat());
        let group = |kind, held: Vec<u8>| message(HEROES, &[amount(1, kind), message(3, &[9; 200]), amount(PARAGON, 42), held].concat());
        let first = group(0, message(CURRENCIES, &[currency(0, 833_593), currency(2, 5), currency(3, 35)].concat()));
        let second = group(1, message(CURRENCIES, &currency(0, 0)));
        let body = [amount(1, 0), message(3, &[1; 9]), first, second, group(2, vec![]), message(21, &[7; 300])].concat();
        let head = mix(&[&HEAD.0[..], &[0x62], &HEAD.1[..], &[0x3C]].concat(), true);
        mix(&[head, body].concat(), false)
    }

    #[test]
    fn currencies_read_and_write() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Currencies"], json!({"Gold": {"Group 1": 833_593, "Group 2": 0}, "Reusable Parts": {"Group 1": 35}}));
        assert_eq!(doc.view["Paragon level"], json!({"Group 1": 42, "Group 2": 42}));
        doc.set("/Currencies/Gold/Group 2", 2_000_000_000.into()).unwrap();
        doc.set("/Currencies/Reusable Parts/Group 1", 1.into()).unwrap();
        doc.set("/Currencies/Reusable Parts/Group 1", 70_000.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len() + 6);
        let again = parse(&out).unwrap();
        assert_eq!(again.view["Currencies"], json!({"Gold": {"Group 1": 833_593, "Group 2": 2_000_000_000}, "Reusable Parts": {"Group 1": 70_000}}));
        // Everything around the amounts stays: a second edit back gives the first file again.
        let mut back = parse(&out).unwrap();
        back.set("/Currencies/Gold/Group 2", 0.into()).unwrap();
        back.set("/Currencies/Reusable Parts/Group 1", 35.into()).unwrap();
        assert_eq!(back.to_bytes().unwrap(), d);
    }

    #[test]
    fn damaged_and_other_files_are_refused() {
        let d = sample();
        assert!(!looks(&d[1..]) && !looks(&[0; 64]) && !looks(b""));
        for end in 0..d.len() {
            let _ = parse(&d[..end]);
        }
        for at in 0..d.len() {
            let mut d = d.clone();
            d[at] ^= 0xFF;
            let _ = parse(&d);
        }
        crate::edit_fuzz::edits_hold("sample", &d, 20);
    }
}
