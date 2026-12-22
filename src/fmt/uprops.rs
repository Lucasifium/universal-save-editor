//! The property lists of Unreal 5.4+ saves (and, in `props4`, those of Unreal 4), read for where each value sits, so a save too large or
//! too nested for the full reader can still have a few values changed in place.

pub fn u32_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
}

/// A length-prefixed text at `at`, and where it ends.
pub fn text(d: &[u8], at: usize) -> Option<(String, usize)> {
    let n = u32_at(d, at)? as u32 as i32;
    let from = at + 4;
    if n >= 0 {
        let n = n as usize;
        if n == 0 {
            return Some((String::new(), from));
        }
        let raw = (n < 100_000).then(|| d.get(from..from + n))??;
        return Some((String::from_utf8_lossy(raw.strip_suffix(b"\0")?).into_owned(), from + n));
    }
    let n = n.unsigned_abs() as usize;
    let raw = (n < 100_000).then(|| d.get(from..from + 2 * n))??;
    let wide: Vec<u16> = raw.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    Some((String::from_utf16_lossy(&wide).trim_end_matches('\0').to_string(), from + 2 * n))
}

/// Skips a property's type (a name, then as many inner types as it says).
pub fn type_name(d: &[u8], at: usize, depth: u8) -> Option<(String, usize)> {
    let (name, mut at) = text(d, at)?;
    let inner = u32_at(d, at)?;
    at += 4;
    if depth > 8 || inner > 6 {
        return None;
    }
    for _ in 0..inner {
        at = type_name(d, at, depth + 1)?.1;
    }
    Some((name, at))
}

/// One property: where its value starts and ends.
#[derive(Debug, Clone)]
pub struct Prop {
    pub name: String,
    pub ty: String,
    pub at: usize,
    pub end: usize,
}

pub type Props = Vec<Prop>;

/// The property list at `at`, up to its closing "None", and where it ends.
pub fn props(d: &[u8], mut at: usize) -> Option<(Props, usize)> {
    let mut out = Props::new();
    loop {
        let (name, next) = text(d, at)?;
        if name == "None" {
            return Some((out, next));
        }
        if name.is_empty() {
            return None;
        }
        let (ty, next) = type_name(d, next, 0)?;
        let size = u32_at(d, next)?;
        let flags = *d.get(next + 4)?;
        let from = next + 5 + if flags & 1 != 0 { 4 } else { 0 } + if flags & 2 != 0 { 16 } else { 0 };
        let end = from.checked_add(size).filter(|&e| e <= d.len())?;
        out.push(Prop { name, ty, at: from, end });
        at = end;
    }
}

/// The property list at `at` the way Unreal 4 writes it, up to its closing "None", and where it ends.
pub fn props4(d: &[u8], mut at: usize) -> Option<(Props, usize)> {
    let mut out = Props::new();
    loop {
        let (name, next) = text(d, at)?;
        if name == "None" {
            return Some((out, next));
        }
        if name.is_empty() {
            return None;
        }
        let (ty, next) = text(d, next)?;
        let size = u32_at(d, next)?;
        let mut from = match ty.as_str() {
            "StructProperty" => text(d, next + 8)?.1 + 16,
            "ArrayProperty" | "ByteProperty" | "EnumProperty" => text(d, next + 8)?.1,
            // Unreal 4.13 does not say what these two hold.
            "SetProperty" | "MapProperty" => match text(d, next + 8).filter(|(of, _)| of.ends_with("Property")) {
                Some((_, after)) if ty == "MapProperty" => text(d, after)?.1,
                Some((_, after)) => after,
                None => next + 8,
            },
            "BoolProperty" => next + 9,
            _ => next + 8,
        };
        from += if *d.get(from)? == 0 { 1 } else { 17 };
        let end = from.checked_add(size).filter(|&e| e <= d.len())?;
        out.push(Prop { name, ty, at: from, end });
        at = end;
    }
}

/// Where the first element of an array of structs in such a list starts, and how many there are.
pub fn structs4(d: &[u8], p: &Prop) -> Option<(usize, usize)> {
    let n = u32_at(d, p.at).filter(|&n| p.ty == "ArrayProperty" && n <= p.end - p.at)?;
    let at = text(d, text(d, p.at + 4)?.1)?.1;
    let at = text(d, at + 8)?.1 + 17;
    (at <= p.end).then_some((n, at))
}

pub fn get<'a>(p: &'a [Prop], name: &str) -> Option<&'a Prop> {
    p.iter().find(|x| x.name == name)
}

/// Where the elements of an array (or, past the removed-keys count, a map) start, and how many.
pub fn elements(d: &[u8], p: &Prop) -> Option<(usize, usize)> {
    let head = if p.ty == "MapProperty" || p.ty == "SetProperty" { 4 } else { 0 };
    if head == 4 && u32_at(d, p.at)? != 0 {
        return None;
    }
    let n = u32_at(d, p.at + head)?;
    // Even the smallest element takes a byte.
    (n <= p.end - p.at).then_some((n, p.at + head + 4))
}

pub fn text_of(d: &[u8], p: &[Prop], name: &str) -> Option<String> {
    Some(text(d, get(p, name)?.at)?.0)
}

pub fn int_at(p: &[Prop], name: &str) -> Option<usize> {
    get(p, name).filter(|x| x.ty == "IntProperty" && x.end - x.at == 4).map(|x| x.at)
}

pub fn int(d: &[u8], p: &[Prop], name: &str) -> Option<i32> {
    Some(u32_at(d, int_at(p, name)?)? as u32 as i32)
}

/// An asset's name in words: "GlowingFragment_Small" gives "Glowing Fragment Small".
pub fn spaced(id: &str) -> String {
    let mut out = String::new();
    let mut last = '_';
    for c in id.chars() {
        let start = last == '_' || last == ' ';
        if c == '_' {
            out.push(' ');
        } else if start {
            out.extend(c.to_uppercase());
        } else {
            if c.is_uppercase() && last.is_lowercase() {
                out.push(' ');
            }
            out.push(c);
        }
        last = c;
    }
    let out = ["Of", "The", "And"].iter().fold(out, |t, w| t.replace(&format!(" {w} "), &format!(" {} ", w.to_lowercase())));
    out.trim().to_string()
}
