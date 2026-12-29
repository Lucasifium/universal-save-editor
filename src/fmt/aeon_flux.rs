//! Aeon Flux on the PlayStation 2: four slots of 0x1000 bytes, each a text with comments that say
//! what the lines below hold, cut off where the slot ends. A CRC-32 (highest bit first, from 0)
//! of the four stands in the last four bytes. A slot that was never played has -1 for its health.

use std::ops::Range;

use super::bytes::u32_at;
use super::fields::{Builder, Checksum, Kind};
use super::find_bytes;
use super::sums::crc32_msb;
use crate::tree::TreeDoc;

pub const KIND: &str = "Aeon Flux save";
const SLOT: usize = 0x1000;
const LEN: usize = SLOT * 4;
const START: &[u8] = b"version: \n";

/// One slot's values and where their text is in the file.
struct Slot<'a> {
    level: &'a str,
    health: Range<usize>,
    /// Each capsule's name and its 0 or 1.
    capsules: Vec<(&'a str, usize)>,
}

/// The line after `label`, with where it is in the file.
fn line<'a>(d: &'a [u8], slot: &Range<usize>, label: &str) -> Option<(&'a str, Range<usize>)> {
    let at = slot.start + find_bytes(&d[slot.clone()], label.as_bytes())? + label.len();
    let len = find_bytes(&d[at..slot.end], b"\n")?;
    Some((std::str::from_utf8(&d[at..at + len]).ok()?, at..at + len))
}

fn slot(d: &[u8], n: usize) -> Option<Slot<'_>> {
    let all = n * SLOT..(n + 1) * SLOT;
    if !d[all.clone()].starts_with(START) {
        return None;
    }
    let (health, at) = line(d, &all, "// health\n")?;
    health.parse::<f64>().ok().filter(|h| (0.0..1e6).contains(h))?;
    let mut out = Slot { level: line(d, &all, "// level\n")?.0, health: at, capsules: Vec::new() };
    let mut from = line(d, &all, "// capsule data\n")?.1.start;
    while let Some(len) = find_bytes(&d[from..all.end], b"\n") {
        let text = std::str::from_utf8(&d[from..from + len]).ok()?;
        let Some((name, rest)) = text.split_once(',') else { break };
        if name == "NULL" || name == "0" || !matches!(rest.as_bytes(), [b'0' | b'1', b',', ..]) {
            break;
        }
        out.capsules.push((name, from + name.len() + 1));
        from += len + 1;
    }
    Some(out)
}

fn slots(d: &[u8]) -> impl Iterator<Item = (usize, Slot<'_>)> {
    (0..4).filter_map(|n| Some((n, slot(d, n)?)))
}

fn health(d: &[u8], s: &Slot) -> u32 {
    std::str::from_utf8(&d[s.health.clone()]).ok().and_then(|t| t.parse::<f64>().ok()).map_or(0, |h| h.round() as u32)
}

/// Every value as a number of its own: a slot's health in four bytes, then a byte for each capsule.
fn values(d: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for (_, s) in slots(d) {
        out.extend(health(d, &s).to_le_bytes());
        out.extend(s.capsules.iter().map(|&(_, at)| d[at] - b'0'));
    }
    out
}

fn put(d: &[u8], values: &[u8]) -> Vec<u8> {
    let mut out = d.to_vec();
    let mut v = 0;
    for (n, s) in slots(d) {
        for (i, &(_, at)) in s.capsules.iter().enumerate() {
            out[at] = b'0' + values[v + 4 + i];
        }
        let new = u32_at(values, v).unwrap_or(0);
        if new != health(d, &s) {
            // Never shorter than before, so that the rest of the slot only ever moves on.
            let text = format!("{:0>w$}", format!("{new}.000000"), w = s.health.len());
            let mut whole = out[n * SLOT..s.health.start].to_vec();
            whole.extend(text.bytes());
            whole.extend(&out[s.health.end..(n + 1) * SLOT]);
            out[n * SLOT..(n + 1) * SLOT].copy_from_slice(&whole[..SLOT]);
        }
        v += 4 + s.capsules.len();
    }
    if out != d {
        let sum = crc32_msb(0, &out[..LEN]);
        out[LEN..].copy_from_slice(&sum.to_le_bytes());
    }
    out
}

pub fn parse(d: &[u8]) -> Option<TreeDoc> {
    if d.len() != LEN + 4 || !d.starts_with(START) || u32_at(d, LEN) != Some(crc32_msb(0, &d[..LEN])) {
        return None;
    }
    let v = values(d);
    let mut b = Builder::new(&v);
    let mut at = 0;
    for (n, s) in slots(d) {
        let slot = format!("Slot {}", n + 1);
        b.info(&["Slots", &slot, "Level"], s.level);
        b.ranged(&["Slots", &slot, "Health"], at, Kind::U32, 1, 1000)?;
        for (i, (name, _)) in s.capsules.iter().enumerate() {
            b.field(&["Capsules", name, &slot], at + 4 + i, Kind::B8)?;
        }
        at += 4 + s.capsules.len();
    }
    b.inside(d, put);
    (at > 0).then(|| b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn save(health: &str) -> Vec<u8> {
        let mut d = Vec::new();
        for (level, health) in [("one.lvl", health), ("new.lvl", "-1.000000"), ("two.lvl", "1000.000000"), ("new.lvl", "-1.000000")] {
            let mut t = format!("version: \n8\n// level\n{level}\n// health\n{health}\n// ammo\n0.000000\n// capsule data\nVid_a,1,0\nIntel_b,0,0\nNULL,0,0\n");
            t += &"0,0,0\n".repeat(SLOT);
            d.extend(&t.as_bytes()[..SLOT]);
        }
        let sum = crc32_msb(0, &d);
        d.extend(sum.to_le_bytes());
        d
    }

    #[test]
    fn changes_health_and_capsules() {
        let d = save("250.500000");
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Slots"], json!({"Slot 1": {"Level": "one.lvl", "Health": 251}, "Slot 3": {"Level": "two.lvl", "Health": 1000}}));
        assert_eq!(doc.to_bytes().unwrap(), d);
        doc.set("/Capsules/Intel_b/Slot 1", json!(true)).unwrap();
        let ticked = doc.to_bytes().unwrap();
        assert!(find_bytes(&ticked, b"250.500000").is_some(), "the health was not touched");
        doc.set("/Slots/Slot 1/Health", json!(1000)).unwrap();
        doc.set("/Slots/Slot 3/Health", json!(7)).unwrap();
        assert!(doc.set("/Slots/Slot 1/Health", json!(1001)).is_err());
        let out = doc.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        assert!(find_bytes(&out, b"\n0007.000000\n").is_some());
        let again = parse(&out).unwrap();
        assert_eq!(again.view["Slots"]["Slot 1"]["Health"], json!(1000));
        assert_eq!(again.view["Slots"]["Slot 3"]["Health"], json!(7));
        assert_eq!(again.view["Capsules"], json!({"Vid_a": {"Slot 1": true, "Slot 3": true}, "Intel_b": {"Slot 1": true, "Slot 3": false}}));
    }

    #[test]
    fn refuses_other_files() {
        let d = save("5.000000");
        assert!(parse(&d[..d.len() - 1]).is_none());
        let mut bad = d.clone();
        bad[40] ^= 1;
        assert!(parse(&bad).is_none());
    }
}
