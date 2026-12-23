//! Unreal Engine 4 properties, read one by one where they are: a name, a type, the size of the
//! value and what describes it, then the value. For saves too large, or too far from a plain
//! Unreal save, for `gvas`.

use super::spans::u32_at;

/// The text at `at` (its length first) and where it ends.
pub fn text(d: &[u8], at: usize) -> Option<(&str, usize)> {
    let from = at + 4;
    let end = from.checked_add(u32_at(d, at)? as usize)?;
    Some((std::str::from_utf8(d.get(from..end)?.strip_suffix(b"\0")?).ok()?, end))
}

pub struct Tag<'a> {
    pub name: &'a str,
    pub kind: &'a str,
    /// Which one this is, when the value is one of a fixed row.
    pub index: u32,
    /// Where the value is, without its description.
    pub at: usize,
    pub end: usize,
}

impl Tag<'_> {
    /// Where the whole number is, when this is one of four bytes.
    pub fn whole(&self) -> Option<usize> {
        (self.kind == "IntProperty" && self.end - self.at == 4).then_some(self.at)
    }
}

/// The property at `at`; None at the end of a list.
pub fn tag(d: &[u8], at: usize) -> Option<Tag<'_>> {
    let (name, at) = text(d, at)?;
    if name == "None" {
        return None;
    }
    let (kind, at) = text(d, at)?;
    let size = u32_at(d, at)? as usize;
    let index = u32_at(d, at + 4)?;
    let at = at + 8;
    let at = match kind {
        "StructProperty" => text(d, at)?.1 + 16,
        "ArrayProperty" | "SetProperty" | "ByteProperty" | "EnumProperty" => text(d, at)?.1,
        "MapProperty" => text(d, text(d, at)?.1)?.1,
        "BoolProperty" => at + 1,
        _ => at,
    };
    let at = at + if *d.get(at)? == 0 { 1 } else { 17 };
    let end = at.checked_add(size).filter(|end| *end <= d.len())?;
    Some(Tag { name, kind, index, at, end })
}

/// The properties from `at` to the end of the list.
pub fn tags(d: &[u8], mut at: usize) -> impl Iterator<Item = Tag<'_>> {
    std::iter::from_fn(move || tag(d, at).inspect(|t| at = t.end))
}

/// The property with this name in the struct `outer`.
pub fn within<'a>(d: &'a [u8], outer: &Tag<'_>, name: &str) -> Option<Tag<'a>> {
    tags(&d[..outer.end], outer.at).find(|t| t.name == name)
}

/// The property lists in an array of structs.
pub fn items<'a>(d: &'a [u8], array: &Tag<'_>) -> Option<Vec<Vec<Tag<'a>>>> {
    let d = &d[..array.end];
    let count = u32_at(d, array.at)?;
    let mut at = tag(d, array.at + 4)?.at;
    let mut out = vec![];
    for _ in 0..count {
        let item: Vec<_> = tags(d, at).collect();
        at = text(d, item.last()?.end)?.1;
        out.push(item);
    }
    Some(out)
}
