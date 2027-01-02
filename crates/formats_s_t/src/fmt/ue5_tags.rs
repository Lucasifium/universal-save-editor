//! Unreal Engine 5.4 properties, read one by one where they are: a name, a type with what it is
//! made of, the size of the value and a mark, then the value.

use super::spans::u32_at;
use super::ue_tags::text;
use std::ops::Range;

pub struct Tag<'a> {
    pub name: &'a str,
    /// The type's own name; what it is made of is passed over.
    pub kind: &'a str,
    pub value: Range<usize>,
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
pub fn tags(d: &[u8], mut at: usize) -> impl Iterator<Item = Tag<'_>> {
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

pub fn find<'a>(d: &'a [u8], at: usize, name: &str, kind: &str) -> Option<Tag<'a>> {
    tags(d, at).find(|t| t.name == name && t.kind == kind)
}

/// The row of bytes that is the part `name`.
pub fn row(d: &[u8], at: usize, name: &str) -> Option<Range<usize>> {
    find(d, at, name, "ArrayProperty").map(|t| t.value)
}

/// The properties in the part `name`: after the size of the row and a mark.
pub fn part<'a>(d: &'a [u8], at: usize, name: &str) -> Option<Vec<Tag<'a>>> {
    let row = row(d, at, name)?;
    Some(tags(&d[..row.end], row.start + 5).collect())
}

pub fn one<'t, 'a>(all: &'t [Tag<'a>], name: &str, kind: &str) -> Option<&'t Tag<'a>> {
    all.iter().find(|t| t.name == name && t.kind == kind)
}

/// The names in a map and where the number of each is.
pub fn map(d: &[u8], part: &[Tag], name: &str) -> Vec<(String, usize)> {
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

/// The property lists in an array of structs.
pub fn items<'a>(d: &'a [u8], list: &Tag) -> Vec<Vec<Tag<'a>>> {
    let d = &d[..list.value.end];
    let mut at = list.value.start + 4;
    let mut out = vec![];
    for _ in 0..u32_at(d, list.value.start).unwrap_or(0) {
        let item: Vec<_> = tags(d, at).collect();
        // Behind the last property stands `None`.
        let Some((_, next)) = text(d, item.last().map_or(at, |t| t.value.end)) else { break };
        out.push(item);
        at = next;
    }
    out
}

/// Properties written out, for the tests of the games that have them.
#[cfg(any(test, feature = "testing"))]
pub mod written {
    pub fn s(t: &str) -> Vec<u8> {
        [&(t.len() as u32 + 1).to_le_bytes()[..], t.as_bytes(), &[0]].concat()
    }

    /// A property whose type is made of `parts`.
    pub fn property(name: &str, kind: &str, parts: &[&str], value: &[u8]) -> Vec<u8> {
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
}
