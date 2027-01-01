//! Amnesia: The Bunker and Amnesia: Rebirth. A checksum, then one zlib stream with everything in
//! the level by name. The scripts write a value as its name, its type, a kind, a size and the
//! value; the engine's own classes write a shorter form without the size.

use super::fields::{Builder, Checksum, Kind};
use super::spans::u32_at;
use crate::tree::TreeDoc;
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use memchr::memmem;
use std::io::{Read, Write};
use std::ops::Range;

pub const BUNKER: &str = "Amnesia: The Bunker save";
pub const REBIRTH: &str = "Amnesia: Rebirth save";

const MAGIC: &[u8] = b"VSXL";
const MOST: usize = 512 << 20;

const LIST: u32 = 3;
const OBJECT: u32 = 4;

/// The most health, then the health.
const FULL: &[u8] = b"mfMaxHealth\0\x09\0\0\0";
const HEALTH: &[u8] = b"mfHealth\0\x09\0\0\0";

/// The game's own checksum, most significant bit first from 0.
fn sum(d: &[u8]) -> u32 {
    const TABLE: [u32; 256] = {
        let mut t = [0; 256];
        let mut i = 0;
        while i < 256 {
            let mut c = (i as u32) << 24;
            let mut bit = 0;
            while bit < 8 {
                c = (c << 1) ^ if c >> 31 == 1 { 0x1378_1807 } else { 0 };
                bit += 1;
            }
            t[i] = c;
            i += 1;
        }
        t
    };
    d.iter().fold(0, |c, b| (c << 8) ^ TABLE[((c >> 24) as u8 ^ b) as usize])
}

pub fn looks(d: &[u8]) -> bool {
    let mut magic = [0; 4];
    d.get(4) == Some(&0x78) && ZlibDecoder::new(&d[4..]).read_exact(&mut magic).is_ok() && magic == MAGIC && u32_at(d, 0) == Some(sum(&d[4..]))
}

fn pack(_: &[u8], data: &[u8]) -> Vec<u8> {
    let mut z = ZlibEncoder::new(vec![0; 4], Compression::default());
    let _ = z.write_all(data);
    let mut out = z.finish().unwrap_or_default();
    let sum = sum(&out[4..]);
    out[..4].copy_from_slice(&sum.to_le_bytes());
    out
}

fn text(d: &[u8], at: usize) -> Option<(&str, usize)> {
    let end = at + memchr::memchr(0, d.get(at..at.checked_add(200)?.min(d.len()))?)?;
    Some((std::str::from_utf8(&d[at..end]).ok()?, end + 1))
}

struct Value<'a> {
    name: &'a str,
    of: &'a str,
    kind: u32,
    at: Range<usize>,
}

/// The script value at `at`.
fn value(d: &[u8], at: usize) -> Option<Value<'_>> {
    let (name, at) = text(d, at)?;
    let (of, at) = text(d, at)?;
    let size = at + 9;
    let end = size.checked_add(u32_at(d, size)? as usize)?;
    let at = size + 5;
    (d.get(at - 1) == Some(&1) && (at..=d.len()).contains(&end)).then_some(Value { name, of, kind: u32_at(d, at - 13)?, at: at..end })
}

/// Every script value called `name`.
fn all<'a>(d: &'a [u8], name: &'a str) -> impl Iterator<Item = Value<'a>> {
    memmem::find_iter(d, name).filter_map(move |at| value(d, at).filter(|v| v.name == name && (at == 0 || !d[at - 1].is_ascii_alphanumeric())))
}

/// What is in the lists of objects at `list`, each object as its values.
fn objects<'a>(d: &'a [u8], list: &Value) -> Option<Vec<Vec<Value<'a>>>> {
    let d = &d[..list.at.end];
    let (_, at) = text(d, list.at.start)?;
    if u32_at(d, at)? != OBJECT {
        return None;
    }
    let mut out = vec![];
    let count = u32_at(d, at + 8)?;
    let mut at = at + 16;
    for _ in 0..count {
        let (_, start) = text(d, at)?;
        let values = u32_at(d, start + 6)?;
        at = start + 10;
        if values == 0 {
            return None;
        }
        let mut object = vec![];
        for _ in 0..values {
            let v = value(d, at)?;
            at = v.at.end;
            object.push(v);
        }
        out.push(object);
    }
    Some(out)
}

/// `GasMask` is "Gas mask".
fn spoken(id: &str) -> String {
    let mut out = String::new();
    for c in id.chars() {
        if c.is_uppercase() && !out.is_empty() {
            out.push(' ');
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

pub fn parse(file: &[u8]) -> Result<TreeDoc, String> {
    let mut d = vec![];
    ZlibDecoder::new(&file[4..]).take(MOST as u64 + 1).read_to_end(&mut d).map_err(|e| e.to_string())?;
    if d.len() > MOST {
        return Err(problem!(TooBig).into());
    }
    let bunker = all(&d, "msInventoryName").next().is_some();
    let mut b = Builder::new(&d);
    if bunker {
        let health = memmem::find_iter(&d, FULL).map(|at| at + FULL.len() + 4).find(|at| d.get(*at..).is_some_and(|rest| rest.starts_with(HEALTH)));
        if let Some(at) = health.map(|at| at + HEALTH.len()) {
            b.ranged(&["Player", "Health"], at, Kind::F32, 0, 1);
        }
        if let Some(fuel) = all(&d, "mlFuelAmount").find(|v| v.of == "int32") {
            b.ranged(&["Player", "Generator fuel"], fuel.at.start, Kind::I32, 0, i32::MAX.into());
        }
    }
    let mut row = 0;
    let mut end = 0;
    for list in all(&d, "mvInventory").filter(|v| v.kind == LIST) {
        // No list stands inside another.
        if list.at.start < end {
            continue;
        }
        end = list.at.end;
        for object in objects(&d, &list).unwrap_or_default() {
            let find = |name| object.iter().find(|v| v.name == name);
            let (Some(kind), Some(amount)) = (find("msType"), find("mlAmount").filter(|v| v.of == "int32")) else { continue };
            row += 1;
            let row = row.to_string();
            b.info(&["Items", &row, "Item"], spoken(text(&d, kind.at.start).map_or("", |t| t.0)));
            b.ranged(&["Items", &row, "Amount"], amount.at.start, Kind::I32, 0, i32::MAX.into());
        }
    }
    if b.is_empty() {
        return Err(problem!(Nothing, "Nothing is carried in this save yet").into());
    }
    b.inside(file, pack);
    Ok(b.finish(if bunker { BUNKER } else { REBIRTH }, Checksum::None).with_note(crate::i18n::tx("Close the game first.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn script(name: &str, of: &str, kind: u32, data: &[u8]) -> Vec<u8> {
        [name.as_bytes(), b"\0", of.as_bytes(), b"\0\0", &kind.to_le_bytes(), &[0; 4], &(data.len() as u32 + 5).to_le_bytes(), &[1], data].concat()
    }

    fn save(items: &[(&str, i32)], more: Vec<u8>) -> Vec<u8> {
        let mut list = vec![];
        for (i, (kind, amount)) in items.iter().enumerate() {
            list.extend([format!("mvInventory_{i}_\0").as_bytes(), &[0; 5], &[1], &2u32.to_le_bytes()].concat());
            list.extend(script("mlAmount", "int32", 0, &amount.to_le_bytes()));
            list.extend(script("msType", "tString", 1, format!("{kind}\0").as_bytes()));
        }
        let size = list.len() as u32;
        let list = [b"__ScriptObject__\0", &OBJECT.to_le_bytes()[..], &[0; 4], &(items.len() as u32).to_le_bytes(), &size.to_le_bytes(), &list].concat();
        pack(&[], &[b"VSXLf\0\0\0", &more[..], &script("mvInventory", "array", LIST, &list)].concat())
    }

    #[test]
    fn items_change_and_the_checksum_follows() {
        assert_eq!(sum(b"\0\0\0\x01"), 0x1378_1807);
        let d = save(&[("ModernOil", 3), ("Matchbook", 2)], vec![]);
        assert!(looks(&d));
        let mut t = parse(&d).unwrap();
        assert_eq!(t.kind_name, REBIRTH);
        assert_eq!(t.view, json!({"Items": {"1": {"Item": "Modern oil", "Amount": 3}, "2": {"Item": "Matchbook", "Amount": 2}}}));
        assert_eq!(t.to_bytes().unwrap(), d);
        t.set("/Items/2/Amount", json!(8)).unwrap();
        let out = t.to_bytes().unwrap();
        assert!(looks(&out) && !looks(&out[..out.len() - 1]));
        assert_eq!(parse(&out).unwrap().view["Items"]["2"]["Amount"], json!(8));
    }

    #[test]
    fn the_player_and_not_a_door_has_the_health() {
        let head = [
            HEALTH, &100f32.to_le_bytes(), FULL, &1f32.to_le_bytes(), HEALTH, &0.25f32.to_le_bytes(),
            &script("msInventoryName", "tString", 1, b"PlayerInventory\0"), &script("mlFuelAmount", "int32", 0, &5i32.to_le_bytes()),
        ].concat();
        let mut t = parse(&save(&[("GasMask", 1)], head)).unwrap();
        assert_eq!(t.kind_name, BUNKER);
        assert_eq!(t.view["Player"], json!({"Health": 0.25, "Generator fuel": 5}));
        assert!(t.set("/Player/Health", json!(2)).is_err());
        t.set("/Player/Health", json!(1)).unwrap();
        assert_eq!(parse(&t.to_bytes().unwrap()).unwrap().view["Player"]["Health"], json!(1.0));
    }
}
