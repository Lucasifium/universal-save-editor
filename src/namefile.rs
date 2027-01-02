//! The file that carries named values from one player to another: the game, the editor's
//! version and, for each name, where it is, its type and a note. Nothing read from a save goes
//! into it. A file someone else made is read as untrusted: size, counts and text lengths are
//! limited, and an entry that doesn't fit is left out.

use crate::hex_view::{NumType, OffsetLabel};
use crate::i18n::tx;
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// The largest file read.
pub const MAX_BYTES: u64 = 1024 * 1024;
/// The most names taken from one file.
pub const MAX_NAMES: usize = 5000;
pub const MAX_NAME: usize = 80;
pub const MAX_NOTE: usize = 300;
pub const MAX_GAME: usize = 120;

/// What a names file holds.
#[derive(Default)]
pub struct Incoming {
    pub game: String,
    /// In the file's order; a later entry for the same place replaces an earlier one.
    pub names: BTreeMap<usize, OffsetLabel>,
    /// Entries left out: no usable position, name or type, or more than [`MAX_NAMES`].
    pub bad: usize,
}

/// One line of text as it may be shown: no control or direction-changing characters, and no
/// longer than `max` characters.
pub fn clean(text: &str, max: usize) -> String {
    let hidden = |c: char| c.is_control() || matches!(c, '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}');
    let shown: String = text.chars().map(|c| if hidden(c) { ' ' } else { c }).collect();
    shown.trim().chars().take(max).collect::<String>().trim_end().to_string()
}

pub fn write(game: &str, names: &BTreeMap<usize, OffsetLabel>) -> String {
    let list: Vec<Value> = names
        .iter()
        .map(|(o, l)| {
            let mut v = json!({ "offset": o, "name": l.name, "type": l.ty.name() });
            if !l.note.is_empty() {
                v["note"] = json!(l.note);
            }
            v
        })
        .collect();
    serde_json::to_string_pretty(&json!({ "game": clean(game, MAX_GAME), "editor": env!("CARGO_PKG_VERSION"), "labels": list })).unwrap_or_default()
}

fn offset(v: &Value) -> Option<usize> {
    let n = match v {
        Value::Number(n) => n.as_u64()?,
        Value::String(s) => {
            let s = s.trim();
            match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
                Some(h) => u64::from_str_radix(h, 16).ok()?,
                None => s.parse().ok()?,
            }
        }
        _ => return None,
    };
    usize::try_from(n).ok()
}

/// A type as written in a names file, or the nearest one for a template-only type.
fn kind(s: &str) -> Option<NumType> {
    NumType::from_name(s).or_else(|| {
        NumType::from_name(match s.to_ascii_lowercase().as_str() {
            "byte" | "bool8" | "bool" => "u8",
            "int" => "i32",
            "bool32" => "u32",
            "float" => "f32",
            _ => return None,
        })
    })
}

/// Reads a names file (`{"labels": [{"offset", "name", "type", "note"}]}`) or a template (its
/// fields).
pub fn read(text: &str) -> Result<Incoming, &'static str> {
    if text.len() as u64 > MAX_BYTES {
        return Err(tx("the file is larger than 1 MB"));
    }
    let not_names = tx("it isn't a names file");
    let v: Value = serde_json::from_str(text).map_err(|_| not_names)?;
    let (list, at, name) = match (v["labels"].as_array(), v["fields"].as_array()) {
        (Some(l), _) => (l, "offset", "name"),
        (None, Some(f)) => (f, "at", "path"),
        _ => return Err(not_names),
    };
    let mut out = Incoming { game: clean(v["game"].as_str().unwrap_or(""), MAX_GAME), bad: list.len().saturating_sub(MAX_NAMES), ..Default::default() };
    for l in list.iter().take(MAX_NAMES) {
        let label = clean(l[name].as_str().unwrap_or(""), MAX_NAME);
        match (offset(&l[at]), l["type"].as_str().and_then(kind)) {
            (Some(o), Some(ty)) if !label.is_empty() => {
                out.names.insert(o, OffsetLabel { name: label, ty, note: clean(l["note"].as_str().unwrap_or(""), MAX_NOTE) });
            }
            _ => out.bad += 1,
        }
    }
    if out.names.is_empty() {
        return Err(tx("it has no names in it"));
    }
    Ok(out)
}

/// Takes out the names that don't lie inside a file of `len` bytes, and says how many.
pub fn keep_inside(names: &mut BTreeMap<usize, OffsetLabel>, len: usize) -> usize {
    let before = names.len();
    names.retain(|&o, l| {
        // A text takes at least one character.
        let size = match l.ty {
            NumType::Ascii => 1,
            NumType::Utf16 => 2,
            ty => ty.size(),
        };
        o.checked_add(size).is_some_and(|end| end <= len)
    });
    before - names.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, ty: NumType, note: &str) -> OffsetLabel {
        OffsetLabel { name: name.into(), ty, note: note.into() }
    }

    #[test]
    fn writes_and_reads_back() {
        let names: BTreeMap<_, _> = [(16, entry("Gold", NumType::U32, "in the bank")), (40, entry("Hero", NumType::Utf16, ""))].into();
        let text = write("Some Game", &names);
        let v: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["editor"], env!("CARGO_PKG_VERSION"));
        let mut keys: Vec<_> = v.as_object().unwrap().keys().collect();
        keys.sort();
        assert_eq!(keys, ["editor", "game", "labels"]);
        let back = read(&text).unwrap();
        assert_eq!((back.game.as_str(), back.bad), ("Some Game", 0));
        assert_eq!(back.names.len(), 2);
        assert_eq!((back.names[&16].name.as_str(), back.names[&16].note.as_str()), ("Gold", "in the bank"));
    }

    #[test]
    fn reads_older_files_and_templates() {
        let back = read(r#"{"labels":[{"offset":64,"name":"Ammo","type":"i16"}]}"#).unwrap();
        assert_eq!(back.names[&64].name, "Ammo");
        let back = read(r#"{"fields":[{"at":"0x10","path":"Gold","type":"int"}]}"#).unwrap();
        assert!(back.names[&16].ty == NumType::I32);
    }

    #[test]
    fn leaves_out_what_does_not_fit() {
        let text = r#"{"labels":[
            {"offset":0,"name":"ok","type":"u8"},
            {"offset":-1,"name":"x","type":"u8"},
            {"offset":1.5,"name":"x","type":"u8"},
            {"offset":4,"name":"","type":"u8"},
            {"offset":4,"name":"x","type":"u128"},
            {"name":"x","type":"u8"},
            7, null, "text", [],
            {"offset":98,"name":"past","type":"u32"},
            {"offset":"0xFFFFFFFFFFFFFFFF","name":"far","type":"u64"},
            {"offset":8,"name":"a\u0000b\u202ec","type":"u8","note":5}
        ]}"#;
        let mut r = read(text).unwrap();
        assert_eq!(r.bad, 9);
        assert_eq!(r.names[&8].name, "a b c");
        assert_eq!(keep_inside(&mut r.names, 100), 2);
        assert_eq!(r.names.keys().copied().collect::<Vec<_>>(), [0, 8]);
    }

    #[test]
    fn limits_size_count_and_lengths() {
        assert!(read(&" ".repeat(MAX_BYTES as usize + 1)).is_err());
        let r = read(&json!({ "labels": [{"offset": 0, "name": "n".repeat(500), "type": "u8", "note": "t".repeat(900)}] }).to_string()).unwrap();
        assert_eq!((r.names[&0].name.len(), r.names[&0].note.len()), (MAX_NAME, MAX_NOTE));
        let many: Vec<Value> = (0..MAX_NAMES + 3).map(|i| json!({"offset": i, "name": "n", "type": "u8"})).collect();
        let r = read(&json!({ "labels": many }).to_string()).unwrap();
        assert_eq!((r.names.len(), r.bad), (MAX_NAMES, 3));
    }

    #[test]
    fn junk_never_crashes() {
        let good = write("G", &[(1, entry("Gold", NumType::U32, "n"))].into()).into_bytes();
        let mut seed = 0x2545_F491_4F6C_DD1Du64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed as usize
        };
        for _ in 0..20_000 {
            let mut data = good.clone();
            for _ in 0..1 + next() % 6 {
                let at = next() % data.len();
                match next() % 4 {
                    0 => data[at] = next() as u8,
                    1 => data.insert(at, b"{}[]\",:0-9e\\"[next() % 12]),
                    2 => drop(data.drain(at..(at + 1 + next() % 8).min(data.len()))),
                    _ => data.truncate(at + 1),
                }
                if data.is_empty() {
                    data.push(b'{');
                }
            }
            if let Ok(mut r) = read(&String::from_utf8_lossy(&data)) {
                keep_inside(&mut r.names, next() % 64);
            }
        }
        for deep in ["[", "{\"labels\":[", "{\"a\":"] {
            assert!(read(&deep.repeat(100_000)).is_err());
        }
    }
}
