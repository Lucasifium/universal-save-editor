//! Absolum saves (`Save.bin`): one protobuf message. Field 17 is a save slot (three of them, the
//! unused ones nearly empty) and field 1 in it is the current state, where field 51 repeats for
//! every named number that lasts between runs: a name and a message with the number in field 1.
//!
//! Which names hold the money and the Radiance level (in 65536ths) is from game-data-absolum
//! (MIT).

use super::fields::{Builder, Checksum};
use crate::tree::TreeDoc;
use std::ops::Range;
use std::sync::Arc;

pub const KIND: &str = "Absolum save";

const SLOT: u64 = 17;
/// The game has three; a few more are allowed for.
const MOST_SLOTS: usize = 10;
const STATE: u64 = 1;
const LASTING: u64 = 51;
const LEVEL: &str = "Radiance level";
const PARTS: u64 = 65_536;
const VALUES: [(&str, &str, i64); 4] = [
    ("Crystals", "Perma.FixRaw.Crystal", 999_999),
    ("Primordial Seeds", "Perma.FixRaw.PrimordialRoot", 999_999),
    ("Imbued Fruits", "Perma.FixRaw.MetaFruit", 999_999),
    (LEVEL, "Perma.Karma_Level", 999),
];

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

/// A field of a message: its number, whether it is a message (or text), and where its value is,
/// with the place where the field itself starts.
struct Field {
    number: u64,
    wide: bool,
    from: usize,
    value: Range<usize>,
}

fn fields(d: &[u8], within: Range<usize>) -> Option<Vec<Field>> {
    let mut out = vec![];
    let mut at = within.start;
    while at < within.end {
        let from = at;
        let tag = varint(d, &mut at)?;
        let start = at;
        let (wide, value) = match tag & 7 {
            0 => {
                varint(d, &mut at)?;
                (false, start..at)
            }
            1 => (false, start..start + 8),
            2 => {
                let n = usize::try_from(varint(d, &mut at)?).ok()?;
                (true, at..at.checked_add(n)?)
            }
            5 => (false, start..start + 4),
            _ => return None,
        };
        at = value.end;
        if tag >> 3 == 0 || at > within.end {
            return None;
        }
        out.push(Field { number: tag >> 3, wide, from, value });
    }
    Some(out)
}

/// The messages that hold a named number, from the outside in, and the number itself.
struct Place {
    around: Vec<(usize, Range<usize>)>,
    number: Range<usize>,
}

fn slots(d: &[u8]) -> Option<Vec<Field>> {
    Some(fields(d, 0..d.len())?.into_iter().filter(|f| f.number == SLOT && f.wide).collect())
}

fn state(d: &[u8], slot: &Field) -> Option<Field> {
    fields(d, slot.value.clone())?.into_iter().find(|f| f.number == STATE && f.wide)
}

fn find(d: &[u8], slot: usize, name: &str) -> Option<Place> {
    let slot = slots(d)?.into_iter().nth(slot)?;
    let state = state(d, &slot)?;
    for entry in fields(d, state.value.clone())?.into_iter().filter(|f| f.number == LASTING && f.wide) {
        let parts = fields(d, entry.value.clone())?;
        let part = |n: u64| parts.iter().find(|f| f.number == n && f.wide);
        if part(1).is_none_or(|f| d[f.value.clone()] != *name.as_bytes()) {
            continue;
        }
        let holder = part(2)?;
        let number = fields(d, holder.value.clone())?.into_iter().find(|f| f.number == 1 && !f.wide)?;
        // A number of a fixed width is not one of these.
        let mut end = number.value.start;
        varint(d, &mut end).filter(|_| end == number.value.end)?;
        let around = [&slot, &state, &entry, holder].map(|f| (f.from, f.value.clone())).to_vec();
        return Some(Place { around, number: number.value });
    }
    None
}

/// Writes a number, which can be longer or shorter than before, and the sizes around it.
fn put(d: &mut Vec<u8>, place: &Place, v: u64) {
    let mut new = vec![];
    put_varint(&mut new, v);
    let mut old = place.number.clone();
    for (from, value) in place.around.iter().rev() {
        let mut tag_end = *from;
        let tag = varint(d, &mut tag_end).unwrap_or_default();
        let inner = [&d[value.start..old.start], &new, &d[old.end..value.end]].concat();
        new.clear();
        put_varint(&mut new, tag);
        put_varint(&mut new, inner.len() as u64);
        new.extend(inner);
        old = *from..value.end;
    }
    d.splice(old, new);
}

fn write(d: &mut Vec<u8>, changes: &[(Arc<str>, String)]) -> Result<(), String> {
    for (tag, value) in changes {
        let (slot, label) = tag.split_once(' ').ok_or("unknown value")?;
        let slot = slot.parse().map_err(|_| "unknown slot")?;
        let (_, name, _) = VALUES.iter().find(|v| v.0 == label).ok_or("unknown value")?;
        let n: u64 = value.parse().map_err(|_| "expected a whole number")?;
        let place = find(d, slot, name).ok_or("the value was not found")?;
        put(d, &place, if label == LEVEL { n * PARTS } else { n });
    }
    Ok(())
}

pub fn looks(d: &[u8]) -> bool {
    d.len() > 64 && matches!(d[0], 0x30 | 0x38) && super::find_bytes(d, b"Perma.Karma_Level").is_some() && slots(d).is_some_and(|s| !s.is_empty())
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    if !looks(d) {
        return Err("Not an Absolum save".into());
    }
    let mut b = Builder::new(d);
    for slot in 0..slots(d).unwrap_or_default().len().min(MOST_SLOTS) {
        let key = (slot + 1).to_string();
        for (label, name, most) in VALUES {
            let Some(place) = find(d, slot, name) else { continue };
            let Some(raw) = varint(d, &mut place.number.clone().start) else { continue };
            let path = ["Slots", &key, label];
            let (now, rest) = if label == LEVEL { (raw / PARTS, raw % PARTS) } else { (raw, 0) };
            if rest == 0 && now <= most as u64 {
                b.count(&path, now as i64, i64::from(label == LEVEL), most, format!("{slot} {label}"));
            } else {
                b.info(&path, now);
            }
        }
    }
    if b.is_empty() {
        return Err("This Absolum save holds nothing to edit yet".into());
    }
    Ok(b.finish_with(KIND, Checksum::None, Some(write)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wide(n: u64, body: &[u8]) -> Vec<u8> {
        let mut out = vec![];
        put_varint(&mut out, n << 3 | 2);
        put_varint(&mut out, body.len() as u64);
        out.extend(body);
        out
    }

    fn named(name: &str, v: u64) -> Vec<u8> {
        let mut n = vec![8];
        put_varint(&mut n, v);
        wide(LASTING, &[wide(1, name.as_bytes()), wide(2, &n)].concat())
    }

    fn sample() -> Vec<u8> {
        let state = [vec![0x10, 1], named("Mis.2PlayerGame", 1), named(VALUES[0].1, 120), named(VALUES[1].1, 0), named(VALUES[2].1, 3), named(VALUES[3].1, 7 * PARTS), named("Perma.Other", 9)].concat();
        let slot = wide(SLOT, &[wide(STATE, &state), wide(2, &[8, 1]), vec![0x18, 5]].concat());
        [vec![0x30, 0, 0x38, 0], wide(9, &[8, 1]), slot, wide(SLOT, &[]), wide(19, b"1.1")].concat()
    }

    #[test]
    fn money_grows_and_shrinks() {
        let d = sample();
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.view["Slots"]["1"]["Crystals"], 120);
        assert_eq!(doc.view["Slots"]["1"][LEVEL], 7);
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert!(doc.set("/Slots/1/Radiance level", 1000.into()).is_err());
        doc.set("/Slots/1/Crystals", 999_999.into()).unwrap();
        doc.set("/Slots/1/Radiance level", 999.into()).unwrap();
        doc.set("/Slots/1/Primordial Seeds", 200.into()).unwrap();
        let out = doc.to_bytes().unwrap();
        let mut again = parse(&out).unwrap();
        assert_eq!(again.view, doc.view);
        for (path, v) in [("/Slots/1/Crystals", 120), ("/Slots/1/Radiance level", 7), ("/Slots/1/Primordial Seeds", 0)] {
            again.set(path, v.into()).unwrap();
        }
        assert_eq!(again.to_bytes().unwrap(), d);
    }

    #[test]
    fn a_damaged_save_never_panics() {
        let d = sample();
        for at in 0..d.len() {
            let _ = parse(&d[..at]);
            for v in [0, 0x7F, 0xFF] {
                let mut bad = d.clone();
                bad[at] = v;
                if let Ok(mut doc) = parse(&bad) {
                    let _ = doc.set("/Slots/1/Crystals", 5_000.into());
                    let _ = doc.to_bytes();
                }
            }
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("made", &sample(), 30);
    }
}
