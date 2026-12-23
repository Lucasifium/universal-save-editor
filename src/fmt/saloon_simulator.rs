//! Saloon Simulator, an Unreal Engine 5.4 save. The game keeps each of its parts as one row of
//! bytes, and the row holds properties again: the wallet in `PlayerData`, the bar's bottles in
//! `BarmanAssistData`, the kitchen's spices in `CookingAssistData`, and in `StorageData` how much
//! the storage room takes and what was bought for the saloon.

use super::fields::{Builder, Checksum, Kind};
use super::spans::u32_at;
use super::ue_tags::text;
use crate::tree::TreeDoc;
use std::collections::HashSet;
use std::ops::Range;

pub const KIND: &str = "Saloon Simulator save";

const CLASS: &[u8] = b"SaloonSimulator.SaloonSaveGame\0";
const FIRST: &[u8] = b"\x0b\0\0\0PlayerData\0\x0f\0\0\0StructProperty\0";

const MONEY: &[u8] = b"\x06\0\0\0Money\0\x0e\0\0\0Int64Property\0";

struct Tag<'a> {
    name: &'a str,
    /// The type's own name; what it is made of is passed over.
    kind: &'a str,
    value: Range<usize>,
}

/// A type and what it is made of, with a count in between.
fn kind(d: &[u8], at: usize, deep: usize) -> Option<(&str, usize)> {
    let (name, at) = text(d, at)?;
    let (mut at, parts) = (at + 4, u32_at(d, at)?);
    if deep == 0 || parts > 4 {
        return None;
    }
    for _ in 0..parts {
        at = kind(d, at, deep - 1)?.1;
    }
    Some((name, at))
}

/// The properties from `at` on, up to the one named `None`.
fn tags(d: &[u8], mut at: usize) -> impl Iterator<Item = Tag<'_>> {
    std::iter::from_fn(move || {
        let (name, next) = text(d, at)?;
        if name == "None" {
            return None;
        }
        let (kind, next) = kind(d, next, 4)?;
        let size = u32_at(d, next)? as usize;
        // Bit 1 of the mark puts the place in a fixed row in front of the value.
        let from = next + 5 + if d.get(next + 4)? & 1 == 1 { 4 } else { 0 };
        at = from.checked_add(size).filter(|end| *end <= d.len())?;
        Some(Tag { name, kind, value: from..at })
    })
}

fn find<'a>(d: &'a [u8], at: usize, name: &str, kind: &str) -> Option<Tag<'a>> {
    tags(d, at).find(|t| t.name == name && t.kind == kind)
}

/// The row of bytes that is the part `name`.
fn row(d: &[u8], at: usize, name: &str) -> Option<Range<usize>> {
    find(d, at, name, "ArrayProperty").map(|t| t.value)
}

/// The properties in the part `name`: after the size of the row and a mark.
fn part<'a>(d: &'a [u8], at: usize, name: &str) -> Option<Vec<Tag<'a>>> {
    let row = row(d, at, name)?;
    Some(tags(&d[..row.end], row.start + 5).collect())
}

/// The wallet stands in a second list, behind bytes the player's class writes on its own.
fn wallet(d: &[u8], me: Range<usize>) -> Option<usize> {
    let at = memchr::memmem::find(&d[me.clone()], MONEY)? + me.start;
    tags(&d[..me.end], at).next().filter(|t| t.value.len() == 8).map(|t| t.value.start)
}

fn one<'t, 'a>(all: &'t [Tag<'a>], name: &str, kind: &str) -> Option<&'t Tag<'a>> {
    all.iter().find(|t| t.name == name && t.kind == kind)
}

/// The names in a map and where the number of each is.
fn map(d: &[u8], part: &[Tag], name: &str) -> Vec<(String, usize)> {
    let mut out = vec![];
    let Some(tag) = one(part, name, "MapProperty") else { return out };
    // Nothing was taken out of the map, and then how many there are.
    if u32_at(d, tag.value.start) != Some(0) {
        return out;
    }
    let mut at = tag.value.start + 8;
    for _ in 0..u32_at(d, at - 4).unwrap_or(0) {
        let Some((name, place)) = text(d, at).filter(|(_, place)| place + 4 <= tag.value.end) else { break };
        out.push((name.to_string(), place));
        at = place + 4;
    }
    out
}

pub fn looks(d: &[u8]) -> bool {
    d.starts_with(b"GVAS") && memchr::memmem::find(&d[..d.len().min(0x2000)], CLASS).is_some()
}

/// `WhiskeyOnRock` is "Whiskey on rock", `Armchair_05b` is "Armchair 05b".
fn spoken(id: &str) -> String {
    let id = id.strip_prefix("BP_").unwrap_or(id);
    let mut out = String::new();
    let mut before = ' ';
    for c in id.chars() {
        if c.is_uppercase() && before.is_lowercase() {
            out.push(' ');
            out.extend(c.to_lowercase());
        } else {
            out.push(if c == '_' { ' ' } else { c });
        }
        before = c;
    }
    out
}

pub fn parse(d: &[u8]) -> Result<TreeDoc, String> {
    let bad = "The saloon's money was not found in this save";
    let root = memchr::memmem::find(d, FIRST).ok_or(bad)?;
    let mut b = Builder::new(d);
    let me = find(d, root, "PlayerData", "StructProperty").and_then(|t| row(d, t.value.start, "PropertiesData")).ok_or(bad)?;
    let money = wallet(d, me).ok_or(bad)?;
    b.field(&["Saloon", "Money"], money, Kind::I64);
    if let Some(bar) = part(d, root, "BarmanAssistData") {
        if let Some(ice) = one(&bar, "GeneratedIceCount", "IntProperty") {
            b.field(&["Saloon", "Ice made"], ice.value.start, Kind::I32);
        }
        for (id, at) in map(d, &bar, "DrinkItemsVolume") {
            b.field(&["Bottles", &spoken(&id)], at, Kind::F32);
        }
    }
    let places = [("CookingAssistData", "SpicesSubcount", "Spices"), ("StorageData", "ItemStorageCapacity", "Storage room"), ("StorageData", "BoughtItems", "Bought for the saloon")];
    let mut seen = HashSet::new();
    for (name, list, group) in places {
        for (id, at) in part(d, root, name).map(|p| map(d, &p, list)).unwrap_or_default() {
            let shown = spoken(&id);
            if seen.insert((group, shown.clone())) {
                b.field(&[group, &shown], at, Kind::I32);
            }
        }
    }
    Ok(b.finish(KIND, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn s(t: &str) -> Vec<u8> {
        [&(t.len() as u32 + 1).to_le_bytes()[..], t.as_bytes(), &[0]].concat()
    }

    /// A property whose type is made of `parts`.
    fn property(name: &str, kind: &str, parts: &[&str], value: &[u8]) -> Vec<u8> {
        let mut out = [s(name), s(kind), (parts.len() as u32).to_le_bytes().to_vec()].concat();
        for p in parts {
            out.extend(s(p));
            out.extend([0; 4]);
        }
        out.extend((value.len() as u32).to_le_bytes());
        out.push(0);
        out.extend(value);
        out
    }

    fn row(name: &str, inner: &[Vec<u8>]) -> Vec<u8> {
        let inner = [&[0][..], &inner.concat(), &s("None"), &[0; 4]].concat();
        property(name, "ArrayProperty", &["ByteProperty"], &[&(inner.len() as u32).to_le_bytes()[..], &inner].concat())
    }

    fn list(name: &str, kind: &str, all: &[(&str, [u8; 4])]) -> Vec<u8> {
        let mut v = [0u32.to_le_bytes(), (all.len() as u32).to_le_bytes()].concat();
        for (id, n) in all {
            v.extend(s(id));
            v.extend(n);
        }
        property(name, "MapProperty", &["NameProperty", kind], &v)
    }

    #[test]
    fn money_bottles_and_goods_are_edited_in_place() {
        let mut d = b"GVAS\x03\0\0\0".to_vec();
        d.extend(s("/Script/SaloonSimulator.SaloonSaveGame"));
        let me = [row("PropertiesData", &[property("First", "BoolProperty", &[], &[]), s("None"), vec![0; 6], property("Money", "Int64Property", &[], &1234i64.to_le_bytes())]), s("None")].concat();
        d.extend(property("PlayerData", "StructProperty", &["PlayerSaveData"], &me));
        d.extend(row("BarmanAssistData", &[list("DrinkItemsVolume", "FloatProperty", &[("SugarSyrup", 350f32.to_le_bytes())]), property("GeneratedIceCount", "IntProperty", &[], &3i32.to_le_bytes())]));
        d.extend(row("StorageData", &[list("BoughtItems", "IntProperty", &[("BP_Vase", 2i32.to_le_bytes()), ("Armchair_05b", 1i32.to_le_bytes())])]));
        d.extend(s("None"));
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(*t.view, json!({"Saloon": {"Money": 1234, "Ice made": 3}, "Bottles": {"Sugar syrup": 350.0}, "Bought for the saloon": {"Vase": 2, "Armchair 05b": 1}}));
        assert_eq!(t.to_bytes().unwrap(), d);
        t.set("/Saloon/Money", json!(99_999)).unwrap();
        t.set("/Bought for the saloon/Vase", json!(5)).unwrap();
        let new = t.to_bytes().unwrap();
        assert_eq!(*parse(&new).unwrap().view, *t.view);
        assert!(parse(&d[..d.len() / 4]).is_err());
    }
}
