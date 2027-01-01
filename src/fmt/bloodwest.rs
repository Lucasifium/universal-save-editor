//! Blood West saves (`.sav`, a zip whose `Payload.bin` is Protocol Buffers). Things, containers
//! and numbers are three lists that point at each other: a container has places with the number
//! of a thing, and a thing has the numbers of its values, each with a name such as
//! `ItemStacked`. The values are fixed-size, so they change in place.

use super::borderlands::pb::varint;
use super::fields::{Builder, Checksum, Kind};
use crate::i18n::tx;
use crate::tree::{unique_key, TreeDoc};
use std::collections::{HashMap, HashSet};
use std::ops::Range;

pub const KIND: &str = "Blood West save";
/// The entry of the zip, and the ones beside it.
pub const ENTRY: &str = "Payload.bin";
pub const BESIDE: [&str; 2] = ["Meta.json", "Thumbnail.png"];
const BAG: &str = "ContainerPlayerInventory";

#[derive(Clone, Debug)]
enum Field {
    Whole(u64),
    /// Where a 32-bit float is.
    Real(usize),
    Part(Range<usize>),
    Other,
}

/// The fields of a message.
fn fields(d: &[u8], at: Range<usize>) -> Option<Vec<(u64, Field)>> {
    let d = d.get(..at.end)?;
    let (mut p, mut out) = (at.start, vec![]);
    while p < at.end {
        let key = varint(d, &mut p)?;
        let v = match key & 7 {
            0 => Field::Whole(varint(d, &mut p)?),
            1 => {
                p = p.checked_add(8)?;
                Field::Other
            }
            2 => {
                let n = usize::try_from(varint(d, &mut p)?).ok()?;
                let from = p;
                p = p.checked_add(n)?;
                Field::Part(from..p)
            }
            5 => {
                p += 4;
                Field::Real(p - 4)
            }
            _ => return None,
        };
        if key >> 3 == 0 || p > at.end {
            return None;
        }
        out.push((key >> 3, v));
    }
    Some(out)
}

/// The first list, which has the things of the map and what the player carries.
fn world(d: &[u8]) -> Option<Range<usize>> {
    let mut p = 0;
    let key = varint(d, &mut p)?;
    let n = usize::try_from(varint(d, &mut p)?).ok()?;
    let end = p.checked_add(n)?;
    (key == 10 && end <= d.len()).then_some(p..end)
}

pub fn looks(d: &[u8]) -> bool {
    d.first() == Some(&10) && world(d).is_some() && memchr::memmem::find(d, BAG.as_bytes()).is_some() && memchr::memmem::find(d, b"PlayerStaminaMax").is_some()
}

/// A code name in words: `AmmoShortSilver` is `Ammo Short Silver`, and a plain `Base` goes.
fn words(code: &str) -> String {
    let mut out = String::new();
    for c in code.strip_suffix("Base").filter(|c| !c.is_empty()).unwrap_or(code).chars() {
        if c.is_ascii_uppercase() && !out.is_empty() {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

struct Named<'a> {
    name: &'a str,
    /// Where the value is. One that is zero is left out.
    at: Option<usize>,
}

#[derive(Default)]
struct Lists<'a> {
    values: HashMap<u64, Named<'a>>,
    things: HashMap<u64, (&'a str, Vec<u64>)>,
    bag: Vec<u64>,
}

fn read(d: &[u8]) -> Option<Lists<'_>> {
    let mut out = Lists::default();
    for (n, f) in fields(d, world(d)?)? {
        let Field::Part(at) = f else { continue };
        if !matches!(n, 3 | 4 | 6) {
            continue;
        }
        let (mut id, mut name, mut real, mut numbers, mut places) = (0, "", None, vec![], vec![]);
        for (m, v) in fields(d, at)? {
            match (m, v) {
                (1, Field::Whole(v)) => id = v,
                (2, Field::Part(at)) => name = std::str::from_utf8(&d[at]).ok()?,
                (3, Field::Real(at)) => real = Some(at),
                (3, Field::Part(at)) if n == 4 => {
                    let mut p = at.start;
                    while p < at.end {
                        numbers.push(varint(&d[..at.end], &mut p)?);
                    }
                }
                (3, Field::Part(at)) if n == 6 => places.push(at),
                _ => {}
            }
        }
        match n {
            3 => {
                out.values.insert(id, Named { name, at: real });
            }
            4 => {
                out.things.insert(id, (name, numbers));
            }
            _ if name == BAG => {
                for at in places {
                    let thing = fields(d, at)?.into_iter().find_map(|(m, v)| match v {
                        Field::Whole(v) if m == 1 => Some(v),
                        _ => None,
                    });
                    out.bag.push(thing.unwrap_or(0));
                }
            }
            _ => {}
        }
    }
    Some(out)
}

fn float(d: &[u8], at: usize) -> f32 {
    f32::from_le_bytes(d[at..at + 4].try_into().expect("four bytes"))
}

/// Adds a value that can go from `least` to `most`, or to what it is already.
fn put(b: &mut Builder, d: &[u8], path: &[&str], at: usize, least: i64, most: f32) {
    let v = float(d, at);
    if v.is_finite() && v >= least as f32 && (0.0..=1e6).contains(&most) {
        let kind = if v.fract() == 0.0 { Kind::F32Int } else { Kind::F32 };
        b.ranged(path, at, kind, least, most.max(v).ceil() as i64);
    }
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let all = read(d).ok_or(problem!(Layout, "this save has a list the editor doesn't know"))?;
    let mut b = Builder::new(d);
    let player = |name: &str| {
        let mut found = all.values.values().filter(|v| v.name == name);
        found.next().and_then(|v| v.at).filter(|_| found.next().is_none())
    };
    for (label, now, most) in [(tx("Health"), "PlayerHp", "PlayerHpMax"), (tx("Stamina"), "PlayerStamina", "PlayerStaminaMax")] {
        if let (Some(now), Some(most)) = (player(now), player(most)) {
            put(&mut b, d, &["Player", label], now, 1, float(d, most));
        }
    }
    let mut names = serde_json::Map::new();
    let mut seen = HashSet::new();
    for thing in all.bag.iter().filter(|t| seen.insert(**t)) {
        let Some((code, numbers)) = all.things.get(thing) else { continue };
        let value = |name: &str| numbers.iter().filter_map(|n| all.values.get(n)).find(|v| v.name == name).and_then(|v| v.at);
        let (Some(now), Some(most)) = (value("ItemStacked"), value("ItemMaxStack")) else { continue };
        let name = unique_key(&names, &words(code));
        put(&mut b, d, &["Bag", &name], now, 1, float(d, most));
        names.insert(name, true.into());
    }
    if b.is_empty() {
        return Err(problem!(NoPlayer, "no player in this save").into());
    }
    Ok(b.finish(KIND, Checksum::None).with_note(tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn part(n: u8, d: &[u8]) -> Vec<u8> {
        [&[n << 3 | 2, d.len() as u8 | 0x80, (d.len() >> 7) as u8], d].concat()
    }

    fn value(id: u8, name: &str, v: f32) -> Vec<u8> {
        part(3, &[&[8, id][..], &part(2, name.as_bytes()), &[0x1D], &v.to_le_bytes()].concat())
    }

    fn save() -> Vec<u8> {
        let thing = |id: u8, name: &str, numbers: &[u8]| part(4, &[&[8, id][..], &part(2, name.as_bytes()), &part(3, numbers)].concat());
        let bag = [part(2, BAG.as_bytes()), part(3, &[8, 1]), part(3, &[8, 2, 16, 5]), part(3, &[8, 3])].concat();
        let all = [
            value(1, "PlayerHp", 80.5),
            value(2, "PlayerHpMax", 100.0),
            value(3, "PlayerStamina", 330.0),
            value(4, "PlayerStaminaMax", 250.0),
            value(5, "ItemMaxStack", 15.0),
            value(6, "ItemStacked", 7.0),
            value(7, "ItemMaxStack", 3.0),
            value(8, "ItemStacked", 1.0),
            thing(1, "AmmoShortBase", &[5, 6]),
            thing(2, "AxeMace", &[]),
            thing(3, "BandageBase", &[7, 8]),
            part(6, &bag),
        ]
        .concat();
        [part(1, &all), vec![0x38, 1]].concat()
    }

    #[test]
    fn stacks_fill_up_to_their_own_limit() {
        let d = save();
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.view, json!({"Player": {"Health": 80.5, "Stamina": 330}, "Bag": {"Ammo Short": 7, "Bandage": 1}}));
        assert!(t.set("/Bag/Ammo Short", 16.into()).is_err());
        assert!(t.set("/Player/Health", 101.into()).is_err());
        t.set("/Bag/Ammo Short", 15.into()).unwrap();
        t.set("/Player/Health", 100.into()).unwrap();
        let out = t.to_bytes().unwrap();
        assert_eq!(out.len(), d.len());
        assert_eq!(parse(&out).unwrap().view, json!({"Player": {"Health": 100, "Stamina": 330}, "Bag": {"Ammo Short": 15, "Bandage": 1}}));
        // The last two bytes are a field of their own.
        assert!((0..d.len() - 2).all(|n| parse(&d[..n]).is_err()));
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold("Payload.bin", &save(), 100);
    }
}
