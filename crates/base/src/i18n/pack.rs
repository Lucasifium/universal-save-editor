//! Reading the translation catalogs. Used by build.rs, which packs them into the program, and by
//! `i18n.rs`, which looks texts up in the packed form.

use std::borrow::Cow;

/// A catalog key: `\\n` is a line break and `\\\\` a backslash.
pub fn unescape_key(line: &str) -> String {
    let mut out = String::new();
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('\\') => out.push('\\'),
                Some(o) => {
                    out.push('\\');
                    out.push(o);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// (English, translation) pairs of a catalog, in file order.
pub fn parse(text: &str) -> Vec<(String, Cow<'_, str>)> {
    let mut out = vec![];
    let mut key: Option<String> = None;
    for line in text.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            key = None;
            continue;
        }
        if let Some(t) = line.strip_prefix("= ") {
            if let Some(k) = key.take() {
                if !t.trim().is_empty() {
                    // Folder paths are often written with the doubled backslashes of the key.
                    let t = if t.contains("\\\\") { Cow::Owned(t.replace("\\\\", "\\")) } else { Cow::Borrowed(t) };
                    out.push((k, t));
                }
            }
        } else {
            key = Some(unescape_key(line));
        }
    }
    out
}

/// The number a text is looked up by. The packed catalogs hold these instead of the English
/// texts, which the program already has. build.rs stops if two texts ever share one.
pub fn text_id(s: &str) -> u64 {
    const K: u64 = 0x9E37_79B9_7F4A_7C15;
    let mix = |h: u64, v: u64| {
        let x = (h ^ v).wrapping_mul(K);
        x ^ (x >> 32)
    };
    let mut parts = s.as_bytes().chunks_exact(8);
    let mut h = s.len() as u64;
    for p in &mut parts {
        h = mix(h, u64::from_le_bytes([p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7]]));
    }
    let mut last = [0u8; 8];
    last[..parts.remainder().len()].copy_from_slice(parts.remainder());
    mix(mix(h, u64::from_le_bytes(last)), K)
}
