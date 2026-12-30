//! War for the Overworld: a saved level.
//!
//! One LZF stream around a BSON document of the whole level, 17 MB and more once unpacked, so only
//! the underlords and their creatures are shown. Numbers keep their size and are changed in place.
//! The `.meta` file beside the save (its name, map and date) is a BSON document of its own.

use super::bytes::{i32_at, size_at};
use super::fields::{unique, Builder, Checksum, Kind};
use super::wasteland3::{lzf_compress, lzf_inflate};
use crate::tree::TreeDoc;

pub const KIND: &str = "War for the Overworld save";
const UNPACKED_MOST: usize = 256 << 20;
/// Far more members than any document of a save has.
const MEMBERS_MOST: usize = 1 << 20;
const DOUBLE: u8 = 1;
const TEXT: u8 = 2;
const DOCUMENT: u8 = 3;
const ARRAY: u8 = 4;
const INT: u8 = 16;

/// The first bytes the stream unpacks to.
fn start(d: &[u8]) -> Option<Vec<u8>> {
    let mut out = vec![];
    let mut at = 0;
    while out.len() < 64 {
        let c = usize::from(*d.get(at)?);
        if c < 32 {
            out.extend(d.get(at + 1..at + 2 + c)?);
            at += c + 2;
        } else {
            let long = c >> 5 == 7;
            let len = if long { usize::from(*d.get(at + 1)?) + 9 } else { (c >> 5) + 2 };
            at += 1 + usize::from(long);
            let from = out.len().checked_sub(((c & 31) << 8 | usize::from(*d.get(at)?)) + 1)?;
            at += 1;
            (from..from + len).for_each(|i| out.push(out[i]));
        }
    }
    Some(out)
}

/// The document's size, an id and the type, which come first.
pub fn looks(d: &[u8]) -> bool {
    start(d).is_some_and(|s| s[4..9] == *b"\x02$id\0" && s.windows(8).any(|w| w == b"WLevel, "))
}

/// The members of the document at `at`: name, type and where the value is.
fn members(d: &[u8], at: usize) -> Option<Vec<(&str, u8, usize)>> {
    let end = at.checked_add(size_at(d, at)?).filter(|&e| e <= d.len() && e > at + 4)? - 1;
    let mut at = at + 4;
    let mut out = vec![];
    while at < end && out.len() < MEMBERS_MOST {
        let kind = d[at];
        let name = at + 1;
        let len = d[name..end].iter().position(|&b| b == 0)?;
        at = name + len + 1;
        out.push((std::str::from_utf8(&d[name..name + len]).ok()?, kind, at));
        let size = match kind {
            DOUBLE | 9 | 17 | 18 => 8,
            TEXT => size_at(d, at)?.checked_add(4)?,
            DOCUMENT | ARRAY => size_at(d, at)?,
            5 => size_at(d, at)?.checked_add(5)?,
            7 => 12,
            8 => 1,
            10 => 0,
            INT => 4,
            _ => return None,
        };
        at = at.checked_add(size)?;
    }
    (at == end).then_some(out)
}

fn find(list: &[(&str, u8, usize)], name: &str, kind: u8) -> Option<usize> {
    list.iter().find(|m| m.0 == name && m.1 == kind).map(|m| m.2)
}

fn text(d: &[u8], at: usize) -> Option<&str> {
    let len = size_at(d, at)?.checked_sub(1)?;
    std::str::from_utf8(d.get(at + 4..(at + 4).checked_add(len)?)?).ok()
}

/// The documents of a list.
fn records<'a>(d: &'a [u8], list: &[(&str, u8, usize)], name: &str) -> Option<Vec<Vec<(&'a str, u8, usize)>>> {
    members(d, find(list, name, ARRAY)?)?.into_iter().filter(|m| m.1 == DOCUMENT).map(|m| members(d, m.2)).collect()
}

fn put_back(outer: &[u8], inner: &[u8]) -> Vec<u8> {
    if lzf_inflate(outer, UNPACKED_MOST).as_deref() == Ok(inner) {
        return outer.to_vec();
    }
    lzf_compress(inner)
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let inner = lzf_inflate(d, UNPACKED_MOST)?;
    view(d, &inner).ok_or_else(|| "This War for the Overworld save can't be read.".into())
}

fn view(outer: &[u8], d: &[u8]) -> Option<TreeDoc> {
    let level = members(d, 0)?;
    let mut b = Builder::new(d);
    b.inside(outer, put_back);
    let mut names = vec![];
    for f in records(d, &level, "_activeFactions")? {
        let name = find(&f, "playerName", TEXT).and_then(|at| text(d, at)).filter(|n| !n.is_empty()).unwrap_or("Underlord");
        let name = unique(&mut names, name);
        for (label, member, kind) in [("Mana", "mana", Kind::F64Int), ("Sins to spend", "UnspentSins", Kind::I32)] {
            if let Some(at) = find(&f, member, if kind == Kind::I32 { INT } else { DOUBLE }) {
                // The most sins in a public save.
                b.limited(&["Underlords", &name, label], at, kind, 0, (kind == Kind::I32).then_some(3));
            }
        }
        for (label, member) in [("Sins earned", "Sins"), ("Aether points", "AetherPoints")] {
            if let Some(n) = find(&f, member, INT).and_then(|at| i32_at(d, at)) {
                b.info(&["Underlords", &name, label], n);
            }
        }
    }
    let mut seen = vec![];
    for u in records(d, &level, "_activeUnits")? {
        let what = find(&u, "_PrefabTemplate_", TEXT).and_then(|at| text(d, at)?.strip_prefix("WUnitTemplate&"));
        let owner = find(&u, "FactionID", INT).and_then(|at| names.get(usize::try_from(i32_at(d, at)?).ok()?));
        let (Some(what), Some(owner)) = (what, owner) else { continue };
        let who = unique(&mut seen, &format!("{}, {owner}", what.replace('_', " ")));
        if let Some(at) = find(&u, "CurrentXPLevel", INT) {
            b.info(&["Creatures", &who, "Level"], i32_at(d, at)?);
        }
        if let Some(at) = find(&u, "HappinessActualValue", DOUBLE) {
            b.ranged(&["Creatures", &who, "Happiness"], at, Kind::F64Int, 0, 100);
        }
    }
    (!names.is_empty()).then(|| b.finish(KIND, Checksum::None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn member(kind: u8, name: &str, value: &[u8]) -> Vec<u8> {
        [&[kind], name.as_bytes(), &[0], value].concat()
    }

    fn string(name: &str, s: &str) -> Vec<u8> {
        member(TEXT, name, &[&(s.len() as u32 + 1).to_le_bytes()[..], s.as_bytes(), &[0]].concat())
    }

    fn document(members: &[Vec<u8>]) -> Vec<u8> {
        let body = members.concat();
        [&(body.len() as u32 + 5).to_le_bytes()[..], &body, &[0]].concat()
    }

    fn sample() -> Vec<u8> {
        let int = |name: &str, v: i32| member(INT, name, &v.to_le_bytes());
        let double = |name: &str, v: f64| member(DOUBLE, name, &v.to_le_bytes());
        let faction = |name: &str| document(&[string("playerName", name), double("mana", 1320.5), int("Sins", 11), int("UnspentSins", 3), int("AetherPoints", 0)]);
        let unit = |owner: i32| document(&[string("_PrefabTemplate_", "WUnitTemplate&Juggernaut"), int("CurrentXPLevel", 2), double("HappinessActualValue", 80.0), int("FactionID", owner)]);
        let list = |docs: &[Vec<u8>]| document(&docs.iter().enumerate().map(|(i, d)| member(DOCUMENT, &i.to_string(), d)).collect::<Vec<_>>());
        document(&[
            string("$id", "1"),
            string("$type", "WLevel, Assembly-CSharp"),
            member(8, "Paused", &[1]),
            member(ARRAY, "_activeFactions", &list(&[faction("Oberon"), faction("Empire")])),
            member(ARRAY, "_activeUnits", &list(&[unit(0), unit(0), unit(1), unit(7)])),
        ])
    }

    #[test]
    fn underlords_and_creatures_change() {
        let d = lzf_compress(&sample());
        assert!(looks(&d));
        let mut doc = parse(&d).unwrap();
        assert_eq!(doc.to_bytes().unwrap(), d);
        assert_eq!(doc.view["Underlords"]["Oberon"]["Mana"], 1320);
        assert_eq!(doc.view["Creatures"].as_object().unwrap().len(), 3);
        let changes = [
            ("/Underlords/Oberon/Mana", json!(1500)),
            ("/Underlords/Empire/Sins to spend", json!(3)),
            ("/Creatures/Juggernaut, Empire/Happiness", json!(100)),
        ];
        for (path, value) in &changes {
            doc.set(path, value.clone()).unwrap();
        }
        let again = parse(&doc.to_bytes().unwrap()).unwrap();
        for (path, value) in &changes {
            assert_eq!(again.view.pointer(path), Some(value), "{path}");
        }
    }

    #[test]
    fn runs_of_edits_hold() {
        crate::edit_fuzz::edits_hold(KIND, &lzf_compress(&sample()), 40);
    }

    #[test]
    fn damaged_documents_are_refused() {
        let d = sample();
        for n in 0..d.len() {
            assert!(view(&[], &d[..n]).is_none());
        }
    }
}
