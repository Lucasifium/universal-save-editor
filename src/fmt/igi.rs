//! Project I.G.I. and I.G.I.-2 (`config.qvm`): the game's own script in compiled form. A head with
//! the places of the names, the texts and the code; the code is one call after another, each with
//! where its arguments start. The mission reached is the last argument of `GOActiveMission`.

use super::bytes::{le32_or_0, put32};
use super::fields::{Builder, Checksum};
use crate::i18n::tx;
use crate::tree::TreeDoc;
use std::ops::Range;
use std::sync::Arc;

pub const FIRST: &str = "Project I.G.I. progress";
pub const SECOND: &str = "I.G.I.-2 progress";
const CALL: &str = "GOActiveMission";
const CODE_LEN: usize = 48;
/// In the second game, where the code ends and more follows.
const CODE_END: usize = 60;

/// What stands for each step in the code; the two games number them differently.
struct Codes {
    symbol: u8,
    call: u8,
    skip: u8,
    zero: u8,
    one: u8,
    byte: u8,
    done: u8,
}

const OLD: Codes = Codes { symbol: 0x0D, call: 0x18, skip: 0x14, zero: 0x10, one: 0x0F, byte: 0x03, done: 0x12 };
const NEW: Codes = Codes { symbol: 0x13, call: 0x07, skip: 0x03, zero: 0x15, one: 0x16, byte: 0x09, done: 0x18 };

fn codes(d: &[u8]) -> Option<&'static Codes> {
    match (d.get(..4)?, le32_or_0(d, 4), le32_or_0(d, 8)) {
        (b"LOOP", 8, 5) => Some(&OLD),
        (b"LOOP", 8, 7) => Some(&NEW),
        _ => None,
    }
}

/// One call: the number of its name, where the places of its arguments stand, where its length
/// stands and its arguments.
struct Call {
    symbol: u8,
    places: Range<usize>,
    length: usize,
    args: Vec<Range<usize>>,
}

fn code(d: &[u8]) -> Option<Range<usize>> {
    let start = le32_or_0(d, 44) as usize;
    let end = start.checked_add(le32_or_0(d, CODE_LEN) as usize)?;
    let whole = match le32_or_0(d, CODE_END) {
        0 => end == d.len(),
        then => end == then as usize && end <= d.len(),
    };
    (start >= 64 && whole && start < end).then_some(start..end)
}

fn calls(d: &[u8], c: &Codes) -> Option<Vec<Call>> {
    let code = code(d)?;
    let (mut p, mut out) = (code.start, vec![]);
    while p + 1 < code.end {
        if d[p] != c.symbol || *d.get(p + 2)? != c.call {
            return None;
        }
        let count = le32_or_0(d, p + 3) as usize;
        let places = p + 7..p + 7 + count.checked_mul(4).filter(|n| *n <= 0x400)?;
        if *d.get(places.end)? != c.skip {
            return None;
        }
        let first = places.end + 5;
        let end = first.checked_add(le32_or_0(d, places.end + 1) as usize)?;
        let mut starts: Vec<usize> = places.clone().step_by(4).map(|at| code.start + le32_or_0(d, at) as usize).collect();
        starts.push(end);
        // The arguments follow one another, each with a zero at its end.
        if starts[0] != first || starts.windows(2).any(|w| w[0] >= w[1]) || *d.get(end)? != c.done {
            return None;
        }
        out.push(Call { symbol: d[p + 1], length: places.end + 1, places, args: starts.windows(2).map(|w| w[0]..w[1]).collect() });
        p = end + 1;
    }
    Some(out)
}

/// The number of a name in the table of names.
fn symbol(d: &[u8], name: &str) -> Option<u8> {
    let (table, texts, len) = (le32_or_0(d, 12) as usize, le32_or_0(d, 16) as usize, le32_or_0(d, 20) as usize);
    d.get(table..table.checked_add(len)?)?;
    (0..len / 4).find(|i| {
        let at = texts.saturating_add(le32_or_0(d, table.saturating_add(i * 4)) as usize);
        d.get(at..at.saturating_add(name.len() + 1)).is_some_and(|t| t.strip_suffix(&[0]) == Some(name.as_bytes()))
    })?.try_into().ok()
}

/// The number an argument stands for.
fn number(arg: &[u8], c: &Codes) -> Option<u8> {
    match *arg {
        [k, 0] if k == c.zero => Some(0),
        [k, 0] if k == c.one => Some(1),
        [k, v, 0] if k == c.byte => Some(v),
        _ => None,
    }
}

pub fn looks(d: &[u8]) -> bool {
    codes(d).is_some() && symbol(d, CALL).is_some()
}

/// The calls with a mission in them.
fn missions<'a>(d: &[u8], all: &'a [Call]) -> impl Iterator<Item = (usize, &'a Call)> {
    let symbol = symbol(d, CALL);
    all.iter().enumerate().filter(move |(_, c)| Some(c.symbol) == symbol)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let c = codes(d).ok_or(problem!(OtherFile, "not an I.G.I. config.qvm"))?;
    let all = calls(d, c).ok_or(problem!(Damaged, "the script in this file can't be read"))?;
    let mut b = Builder::new(d);
    let first = std::ptr::eq(c, &OLD);
    for (i, call) in missions(d, &all) {
        let arg = |n: usize| call.args.get(n).and_then(|a| number(&d[a.clone()], c));
        let (label, now, most) = match (first, call.args.len()) {
            (true, 1) => (tx("Active mission"), arg(0), 14),
            (false, 2) => match arg(0) {
                Some(0) => (tx("Active mission, easy"), arg(1), 18),
                Some(1) => (tx("Active mission, medium"), arg(1), 18),
                Some(2) => (tx("Active mission, hard"), arg(1), 18),
                _ => continue,
            },
            _ => continue,
        };
        if let Some(now) = now {
            b.count(&["Campaign", label], now.into(), 0, most, i.to_string());
        }
    }
    if b.is_empty() {
        return Err("this file doesn't say which mission was reached".into());
    }
    Ok(b.finish_with(if first { FIRST } else { SECOND }, Checksum::None, Some(store)))
}

/// Writes the new missions; what comes after a longer or shorter number moves.
fn store(d: &mut Vec<u8>, edits: &[(Arc<str>, String)]) -> Result<(), String> {
    const DAMAGED: &str = "the script in this file can't be read";
    let c = codes(d).ok_or(DAMAGED)?;
    for (tag, value) in edits {
        let all = calls(d, c).ok_or(DAMAGED)?;
        let at = tag.parse::<usize>().map_err(|e| e.to_string())?;
        let (call, value) = (all.get(at).ok_or(DAMAGED)?, value.parse::<u8>().map_err(|e| e.to_string())?);
        let arg = call.args.last().ok_or(DAMAGED)?.clone();
        let new = match value {
            0 => vec![c.zero, 0],
            1 => vec![c.one, 0],
            v => vec![c.byte, v, 0],
        };
        let moved = |old: u32| (old + new.len() as u32).wrapping_sub(arg.len() as u32);
        for at in all[at + 1..].iter().flat_map(|c| c.places.clone().step_by(4)).chain([call.length, CODE_LEN]).chain((le32_or_0(d, CODE_END) != 0).then_some(CODE_END)) {
            let now = moved(le32_or_0(d, at));
            put32(d, at, now);
        }
        d.splice(arg, new);
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Three calls: one with no arguments, the missions, and one after them.
    pub fn sample(second: bool) -> Vec<u8> {
        let c = if second { &NEW } else { &OLD };
        let names = ["GOStart", CALL, "GOGameDiff"];
        let mut texts = vec![];
        let mut table = vec![];
        for n in names {
            table.extend((texts.len() as u32).to_le_bytes());
            texts.extend(n.as_bytes());
            texts.push(0);
        }
        let mut code: Vec<u8> = vec![];
        let mission: Vec<Vec<u8>> = if second { vec![vec![c.zero, 0], vec![c.zero, 0]] } else { vec![vec![c.zero, 0]] };
        for (symbol, args) in [(0, vec![vec![c.one, 0]]), (1, mission), (2, vec![vec![c.byte, 2, 0]])] {
            code.extend([c.symbol, symbol, c.call]);
            code.extend((args.len() as u32).to_le_bytes());
            let mut at = code.len() + args.len() * 4 + 5;
            for a in &args {
                code.extend((at as u32).to_le_bytes());
                at += a.len();
            }
            code.push(c.skip);
            code.extend((args.concat().len() as u32).to_le_bytes());
            code.extend(args.concat());
            code.push(c.done);
        }
        code.push(0);
        let head = 64;
        let end = head + (12 + texts.len() + code.len()) as u32;
        let mut d = b"LOOP".to_vec();
        for v in [8, if second { 7 } else { 5 }, head, head + 12, 12, texts.len() as u32, 0, 0, 0, 0, head + 12 + texts.len() as u32, code.len() as u32, 0, 0, if second { end } else { 0 }] {
            d.extend(v.to_le_bytes());
        }
        let after = if second { &b"Hello"[..] } else { b"" };
        [&d[..], &table, &texts, &code, after].concat()
    }

    #[test]
    fn a_longer_number_moves_the_calls_after_it() {
        for (second, path, most) in [(false, "/Campaign/Active mission", 14), (true, "/Campaign/Active mission, easy", 18)] {
            let d = sample(second);
            let mut doc = parse(&d).unwrap();
            assert_eq!(doc.to_bytes().unwrap(), d);
            doc.set(path, most.into()).unwrap();
            let out = doc.to_bytes().unwrap();
            assert_eq!(out.len(), d.len() + 1);
            let mut again = parse(&out).unwrap();
            assert_eq!(again.view, doc.view);
            assert!(again.set(path, (most + 1).into()).is_err());
            again.set(path, 0.into()).unwrap();
            assert_eq!(again.to_bytes().unwrap(), d);
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("sample", &sample(true), 30);
    }
}
